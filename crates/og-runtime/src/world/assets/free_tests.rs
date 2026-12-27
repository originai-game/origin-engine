//! Freeing what a game makes at run time: made, freed and made again any
//! number of times, a registry and a snapshot hold what one made once
//! holds, and a world that frees its assets before starting again reads no
//! difference from a fresh start.

use crate::host::wire::{WireValue, encode_value};
use crate::{
    Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_engine_destroy, og_game_game,
    og_host_begin_bundle, og_world_despawn, og_world_insert, og_world_spawn, set_hooks,
};
use og_core::lock;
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

fn spawn(world: u32, components: &[(&str, Value)]) -> f64 {
    let e = og_world_spawn(world, Some(&wire(json!({ "bare": true })))).unwrap() as f64;
    for (ty, v) in components {
        og_world_insert(world, e, (*ty).into(), Some(&wire(v.clone()))).unwrap();
    }
    e
}

fn snapshot_len(world: u32) -> usize {
    crate::world_snapshot_bytes(world).unwrap().len()
}

/// Makes with `make` and frees with `free` `n` times, then makes once
/// more: the snapshot is as long as a fresh engine's that made it once,
/// and `held` (the registry's count) is one more than before any.
fn holds_one(
    make: impl Fn(u32) -> u64,
    free: impl Fn(u32, u64) -> Result<(), String>,
    held: impl Fn(u32) -> usize,
) -> (u32, u64) {
    let fresh = make_engine();
    let before = held(fresh);
    make(fresh);
    let (once, once_held) = (snapshot_len(fresh), held(fresh));
    assert_eq!(once_held, before + 1);
    let _ = og_engine_destroy(fresh);

    let e = make_engine();
    let mut last = 0;
    for _ in 0..5 {
        let h = make(e);
        assert_ne!(h, last, "a freed handle is never given again");
        free(e, h).unwrap();
        let again = free(e, h).unwrap_err();
        assert!(!again.is_empty());
        last = h;
    }
    let h = make(e);
    assert_eq!(held(e), once_held);
    assert_eq!(snapshot_len(e), once);
    (e, h)
}

fn navs(world: u32) -> usize {
    crate::bind::agents::with(world, |m| lock(&m.navs).entries.len()).unwrap()
}

fn grid(world: u32) -> u64 {
    crate::og_nav_grid(
        world,
        Some(&wire(json!({ "width": 8, "height": 8, "cellSize": 1 }))),
    )
    .unwrap()
}

#[test]
fn a_nav_grid_made_freed_and_made_again_holds_one() {
    let (e, g) = holds_one(grid, |e, h| crate::og_nav_destroy(e, h as f64), navs);
    // In use: an agent on it, then a flow field over it, refuse the free.
    let agent = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.NavAgent", json!({ "nav": g })),
        ],
    );
    let refused = crate::og_nav_destroy(e, g as f64).unwrap_err();
    assert!(refused.contains("og.NavAgent"), "{refused}");
    og_world_despawn(e, agent).unwrap();
    let flow =
        crate::og_nav_flow_field(e, Some(&wire(json!({ "grid": g, "targets": [] })))).unwrap();
    let refused = crate::og_nav_destroy(e, g as f64).unwrap_err();
    assert!(refused.contains("flow field"), "{refused}");
    crate::og_nav_destroy(e, flow as f64).unwrap();
    crate::og_nav_destroy(e, g as f64).unwrap();
    assert_eq!(navs(e), 0);
    let _ = og_engine_destroy(e);
}

/// A world restored to before a free keeps an agent naming the freed
/// grid: it plans as one with nav 0, straight at its target through the
/// wall the grid had.
#[test]
fn an_agent_on_a_freed_grid_moves_straight() {
    let e = make_engine();
    // A wall at x = 3 but for the top row.
    let mut costs = vec![1u32; 64];
    for y in 0..7 {
        costs[y * 8 + 3] = 0;
    }
    let walled = |e: u32| {
        crate::og_nav_grid(
            e,
            Some(&wire(
                json!({ "width": 8, "height": 8, "cellSize": 1, "costs": costs }),
            )),
        )
        .unwrap()
    };
    let agent_on = |e: u32, g: u64| {
        spawn(
            e,
            &[
                (
                    "og.Transform",
                    json!({ "position": { "x": 0.5, "y": 0, "z": 0.5 } }),
                ),
                (
                    "og.NavAgent",
                    json!({ "nav": g, "target": { "x": 6.5, "y": 0, "z": 0.5 }, "seeking": true }),
                ),
            ],
        )
    };
    let corners = |e: u32, agent: f64| {
        tick(e);
        crate::og_nav_path_of(e, agent).unwrap().points.len()
    };
    let g = walled(e);
    let agent = agent_on(e, g);
    let save = crate::og_world_snapshot(e, None).unwrap();
    assert!(corners(e, agent) > 2, "the grid goes round the wall");
    crate::og_world_restore(e, save.clone(), None).unwrap();
    og_world_despawn(e, agent).unwrap();
    crate::og_nav_destroy(e, g as f64).unwrap();
    crate::og_world_restore(e, save, None).unwrap();
    assert_eq!(corners(e, agent), 2);
    let _ = og_engine_destroy(e);
}

#[test]
fn a_path_made_freed_and_made_again_holds_one() {
    let line = |e: u32| {
        crate::og_path_create(
            e,
            Some(&wire(json!({ "points": [{ "x": 0, "y": 0, "z": 0 }, { "x": 4, "y": 0, "z": 0 }], "kind": "linear" }))),
        )
        .unwrap()
    };
    let (e, p) = holds_one(
        line,
        |e, h| crate::og_path_destroy(e, h as f64),
        crate::bind::timeline::live_paths,
    );
    let samples = || crate::og_path_sample_many(e, p as f64, &wire(json!([1.25, 0.25, -0.25])));
    let batch = samples().unwrap();
    for (i, t) in [1.25, 0.25, -0.25].into_iter().enumerate() {
        let s = crate::og_path_sample(e, p as f64, t).unwrap();
        let xyz = i * 3..i * 3 + 3;
        assert_eq!(batch.positions[xyz.clone()], s.position.to_array());
        assert_eq!(batch.tangents[xyz.clone()], s.tangent.to_array());
        assert_eq!(batch.ups[xyz], s.up.to_array());
    }
    let rider = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.PathFollower", json!({ "path": p })),
        ],
    );
    let refused = crate::og_path_destroy(e, p as f64).unwrap_err();
    assert!(refused.contains("og.PathFollower"), "{refused}");
    og_world_despawn(e, rider).unwrap();
    crate::og_path_destroy(e, p as f64).unwrap();
    assert!(crate::og_path_length(e, p as f64).is_err());
    assert!(samples().is_err());
    let _ = og_engine_destroy(e);
}

#[test]
fn a_tilemap_made_freed_and_made_again_holds_one() {
    let map = |e: u32| {
        crate::og_tilemap_create(
            e,
            Some(&wire(
                json!({ "width": 4, "height": 4, "tileSize": 1, "layers": [] }),
            )),
        )
        .unwrap()
        .map
    };
    let (e, m) = holds_one(
        map,
        |e, h| crate::og_tilemap_destroy(e, h as f64),
        crate::present::feel::live_maps,
    );
    // World state: a restore to before the free makes it again.
    let save = crate::og_world_snapshot(e, None).unwrap();
    crate::og_tilemap_destroy(e, m as f64).unwrap();
    assert_eq!(crate::present::feel::live_maps(e), 0);
    crate::og_world_restore(e, save, None).unwrap();
    assert_eq!(crate::present::feel::live_maps(e), 1);
    let shown = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.Tilemap", json!({ "map": m })),
        ],
    );
    let refused = crate::og_tilemap_destroy(e, m as f64).unwrap_err();
    assert!(refused.contains("og.Tilemap"), "{refused}");
    og_world_despawn(e, shown).unwrap();
    crate::og_tilemap_destroy(e, m as f64).unwrap();
    let _ = og_engine_destroy(e);
}

fn voxels(e: u32) -> u64 {
    crate::og_voxels_create(
        e,
        Some(&wire(json!({ "size": { "x": 8, "y": 4, "z": 8 } }))),
    )
    .unwrap()
}

#[test]
fn a_voxel_grid_made_freed_and_made_again_holds_one() {
    let grids = |world: u32| {
        let eng = crate::engine::engine(world).unwrap();
        let physics = eng.state.borrow().physics.clone();
        physics.unwrap().voxel_grids()
    };
    let (e, g) = holds_one(voxels, |e, h| crate::og_voxels_destroy(e, h as f64), grids);
    let g = g as f64;
    let floor = json!({ "min": { "x": 0, "y": 0 }, "max": { "x": 7, "y": 1, "z": 7 }, "value": 5 });
    crate::og_voxels_fill(e, g, Some(&wire(floor))).unwrap();
    let ground = spawn(
        e,
        &[
            (
                "og.Transform",
                json!({ "position": { "x": 10, "y": 0, "z": 0 } }),
            ),
            ("og.Collider", json!({ "shape": "voxels", "mesh": g })),
        ],
    );
    let ball = spawn(
        e,
        &[
            (
                "og.Transform",
                json!({ "position": { "x": 13.5, "y": 2.5, "z": 3.5 } }),
            ),
            ("og.RigidBody", json!({})),
            ("og.Collider", json!({ "shape": "sphere", "radius": 0.5 })),
        ],
    );
    let under = || {
        let point = wire(json!({ "x": 13.5, "y": 1.9, "z": 3.5 }));
        let c = crate::og_voxels_cell_at(e, ground, &point).unwrap();
        (c.x, c.y, c.z, c.inside, c.value)
    };
    assert_eq!(under(), (3, 1, 3, true, 5));
    let point = wire(json!({ "x": 0, "y": 0, "z": 0 }));
    assert!(crate::og_voxels_cell_at(e, ball, &point).is_err());
    for _ in 0..30 {
        tick(e);
    }
    let height = || {
        let eng = crate::engine::engine(e).unwrap();
        let w = eng.world_ref().unwrap();
        let ball = og_ecs::Entity::from_bits(ball as u64);
        w.matrix_world(ball).unwrap().w_axis.y
    };
    assert!((height() - 2.5).abs() < 0.01, "{}", height());
    // World state: a restore undoes the digging and the free.
    let save = crate::og_world_snapshot(e, None).unwrap();
    let dig = json!({ "x": 3, "y": 1, "z": 3, "value": 0 });
    crate::og_voxels_set(e, g, Some(&wire(dig))).unwrap();
    assert_eq!(crate::og_voxels_get(e, g, 3, 1, 3), 0);
    for _ in 0..60 {
        tick(e);
    }
    assert!((height() - 1.5).abs() < 0.02, "{}", height());
    let refused = crate::og_voxels_destroy(e, g).unwrap_err();
    assert!(refused.contains("og.Collider"), "{refused}");
    og_world_despawn(e, ground).unwrap();
    crate::og_voxels_destroy(e, g).unwrap();
    assert_eq!(grids(e), 0);
    crate::og_world_restore(e, save, None).unwrap();
    assert_eq!(under(), (3, 1, 3, true, 5));
    let _ = og_engine_destroy(e);
}

fn live_meshes(world: u32) -> usize {
    let eng = crate::engine::engine(world).unwrap();
    let rs = eng.render.borrow();
    rs.geometries
        .iter()
        .filter(|(_, m)| rs.scene.contains_mesh(**m))
        .count()
}

fn live_materials(world: u32) -> usize {
    let eng = crate::engine::engine(world).unwrap();
    let rs = eng.render.borrow();
    rs.materials
        .iter()
        .filter(|(_, m)| rs.scene.contains_material(**m))
        .count()
}

#[test]
fn a_geometry_made_freed_and_made_again_holds_one() {
    let cube = |e: u32| {
        crate::og_render_box_geometry(
            e,
            Some(&wire(json!({ "width": 1, "height": 1, "depth": 1 }))),
        )
        .unwrap()
    };
    let (e, g) = holds_one(
        cube,
        |e, h| crate::og_render_destroy_geometry(e, h as f64),
        live_meshes,
    );
    let paint = crate::og_render_standard_material(e, Some(&wire(json!({})))).unwrap();
    let mesh = json!({ "geometry": g, "material": paint });
    let shown = spawn(e, &[("og.Transform", json!({})), ("og.Mesh", mesh)]);
    let refused = crate::og_render_destroy_geometry(e, g as f64).unwrap_err();
    assert!(refused.contains("og.Mesh"), "{refused}");
    let refused = crate::og_render_destroy_material(e, paint as f64).unwrap_err();
    assert!(refused.contains("og.Mesh"), "{refused}");
    og_world_despawn(e, shown).unwrap();
    crate::og_render_destroy_geometry(e, g as f64).unwrap();
    assert!(crate::og_render_geometry_info(e, g as f64).is_err());
    // Its physics mesh goes with it.
    let eng = crate::engine::engine(e).unwrap();
    assert!(!eng.state.borrow().physics_meshes.contains_key(&g));
    let _ = og_engine_destroy(e);
}

#[test]
fn restart_compares_a_cloth_material_by_its_pixels_not_the_texture_slot() {
    let e = make_engine();
    let make = |red: u8, roughness: f64| {
        let desc = WireValue::Object([("rgba".into(), WireValue::U8(vec![red, 0, 0, 255]))].into());
        let image =
            crate::og_load_image_pixels(e, "flag".into(), Some(&encode_value(&desc))).unwrap();
        let paint = wire(json!({ "map": image.texture, "roughness": roughness }));
        let m = crate::og_render_standard_material(e, Some(&paint)).unwrap();
        let names = crate::world_handle_names(e, "og.Cloth", "material", m);
        assert!(!names.is_empty());
        (image.texture, names)
    };
    let (first, expected) = make(220, 0.75);
    let (second, again) = make(220, 0.75);
    assert_ne!(first, second);
    assert_eq!(expected, again);
    assert_ne!(expected, make(221, 0.75).1);
    assert_ne!(expected, make(220, 0.5).1);
    let _ = og_engine_destroy(e);
}

#[test]
fn an_image_said_to_be_cut_out_keeps_its_coverage_in_its_mips() {
    let e = make_engine();
    let mips = |cutout: f64| {
        let desc = [
            ("rgba".into(), WireValue::U8(vec![255; 4])),
            ("cutout".into(), WireValue::Number(cutout)),
        ];
        let desc = encode_value(&WireValue::Object(desc.into()));
        let image = crate::og_load_image_pixels(e, "leaves".into(), Some(&desc)).unwrap();
        let eng = crate::engine::engine(e).unwrap();
        let rs = eng.render.borrow();
        let slot = crate::world::assets::index_of(image.texture as f64).unwrap();
        let texture = rs.textures.get(slot).copied().unwrap();
        rs.scene.texture(texture).unwrap().mips
    };
    assert_eq!(mips(0.), og_render::Mips::Generate);
    assert_eq!(mips(4.), og_render::Mips::Cutout { tiles: 4 });
    let _ = og_engine_destroy(e);
}

#[test]
fn a_material_made_freed_and_made_again_holds_one() {
    let red = |e: u32| {
        crate::og_render_standard_material(
            e,
            Some(&wire(json!({ "color": { "r": 1, "g": 0, "b": 0 } }))),
        )
        .unwrap()
    };
    let (e, m) = holds_one(
        red,
        |e, h| crate::og_render_destroy_material(e, h as f64),
        live_materials,
    );
    crate::og_render_destroy_material(e, m as f64).unwrap();
    let refused = crate::og_render_update_material(e, m as f64, Some(&wire(json!({}))));
    assert!(refused.is_err());
    let _ = og_engine_destroy(e);
}

/// An og.Mesh restored to name a destroyed geometry draws nothing, also
/// once another geometry took its renderer slot.
#[test]
fn a_mesh_naming_a_destroyed_geometry_draws_nothing() {
    let e = make_engine();
    let g = crate::og_render_box_geometry(e, Some(&wire(json!({ "width": 1 })))).unwrap();
    let paint = crate::og_render_standard_material(e, Some(&wire(json!({})))).unwrap();
    let shown = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.Mesh", json!({ "geometry": g, "material": paint })),
        ],
    );
    let save = crate::og_world_snapshot(e, None).unwrap();
    og_world_despawn(e, shown).unwrap();
    crate::og_render_destroy_geometry(e, g as f64).unwrap();
    let other = crate::og_render_box_geometry(e, Some(&wire(json!({ "width": 2 })))).unwrap();
    crate::og_world_restore(e, save, None).unwrap();
    tick(e);
    let eng = crate::engine::engine(e).unwrap();
    crate::engine::extract_frame(&eng, &eng.world_ref().unwrap(), None, false).unwrap();
    let rs = eng.render.borrow();
    let other_mesh = rs.geometries[crate::world::assets::index_of(other as f64).unwrap()];
    assert!(
        rs.scene
            .objects
            .instances
            .iter()
            .all(|i| i.mesh != other_mesh),
        "the restored og.Mesh must not draw the geometry that took the slot"
    );
    assert!(rs.scene.objects.instances.is_empty());
    drop(rs);
    let _ = og_engine_destroy(e);
}

fn live_targets(world: u32) -> usize {
    let eng = crate::engine::engine(world).unwrap();
    let rs = eng.render.borrow();
    rs.views.targets.iter().filter(|(_, t)| t.is_some()).count()
}

#[test]
fn a_render_target_made_freed_and_made_again_holds_one() {
    let target = |e: u32| {
        crate::og_render_render_target(
            e,
            Some(&wire(json!({ "width": 64, "height": 64, "depth": true }))),
        )
        .unwrap()
        .target
    };
    let (e, t) = holds_one(
        target,
        |e, h| crate::og_render_destroy_render_target(e, h as f64),
        live_targets,
    );
    let view = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.CameraView", json!({ "target": t })),
        ],
    );
    let refused = crate::og_render_destroy_render_target(e, t as f64).unwrap_err();
    assert!(refused.contains("og.CameraView"), "{refused}");
    og_world_despawn(e, view).unwrap();
    crate::og_render_destroy_render_target(e, t as f64).unwrap();
    let _ = og_engine_destroy(e);
}

/// og-host-node's restart check of engine `world` against `start`, the
/// snapshot bytes of a fresh start.
fn restart_check(world: u32, start: &[u8]) -> og_net::state::RestartDiff {
    use og_net::Snapshot;
    let mut start = Snapshot::decode(start).unwrap();
    let mut now = Snapshot::decode(&crate::world_snapshot_bytes(world).unwrap()).unwrap();
    let stamps = crate::world_clock_fields(world);
    for s in [&mut start, &mut now] {
        for t in &mut s.types {
            for f in &mut t.schema.fields {
                if let Some((_, g)) = stamps
                    .iter()
                    .find(|(ty, g)| *ty == t.name && g.name == f.name && g.ty == f.ty)
                {
                    f.unit = g.unit.clone();
                    f.default = g.default.clone();
                }
            }
        }
    }
    // The clock, as og run leaves it out.
    let mut ignore = og_net::state::Ignore::new();
    ignore.insert("og.Time".into(), Vec::new());
    ignore.insert("og.TimeScale".into(), vec!["elapsed".into()]);
    ignore.insert("og.WindState".into(), Vec::new());
    for name in crate::world_input_events(world) {
        ignore.insert(name, Vec::new());
    }
    let forms = |name: &str, bytes: &[u8]| {
        let blocks = [(name.to_owned(), bytes.to_vec())];
        match crate::world_block_forms(world, &blocks) {
            Ok(mut v) => v.pop().flatten(),
            Err(e) => Some(Err(e)),
        }
    };
    let names = |ty: &str, field: &str, h: u64| crate::world_handle_names(world, ty, field, h);
    og_net::state::restart_diff(&start, &now, &ignore, &forms, &names)
}

fn told(d: &og_net::state::RestartDiff) -> String {
    format!(
        "components {:?} names {:?} missing {:?} extra {:?} resources {:?} events {:?} blocks {:?} records {:?}",
        d.components, d.names, d.missing, d.extra, d.resources, d.events, d.blocks, d.records
    )
}

fn instance_bytes(x: f32, z: f32) -> Vec<u8> {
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
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}

/// A level's run-time assets and what names them.
struct Level {
    entities: Vec<f64>,
    grid: u64,
    set: f64,
    geometry: u64,
    material: u64,
    path: u64,
    map: u64,
    voxels: u64,
}

fn start_level(e: u32) -> Level {
    let grid = grid(e);
    let set =
        crate::og_terrain_create_instances(e, &wire(json!(instance_bytes(1.0, 2.0)))).unwrap();
    let geometry = crate::og_render_box_geometry(e, Some(&wire(json!({ "width": 1 })))).unwrap();
    let material = crate::og_render_standard_material(e, Some(&wire(json!({})))).unwrap();
    let path = crate::og_path_create(
        e,
        Some(&wire(json!({ "points": [{ "x": 0, "y": 0, "z": 0 }, { "x": 4, "y": 0, "z": 0 }], "kind": "linear" }))),
    )
    .unwrap();
    let map = crate::og_tilemap_create(
        e,
        Some(&wire(
            json!({ "width": 4, "height": 4, "tileSize": 1, "layers": [] }),
        )),
    )
    .unwrap()
    .map;
    let voxels = voxels(e);
    let entities = vec![
        spawn(
            e,
            &[
                ("og.Transform", json!({})),
                ("og.Collider", json!({ "shape": "voxels", "mesh": voxels })),
            ],
        ),
        spawn(
            e,
            &[
                (
                    "og.Transform",
                    json!({ "position": { "x": 0.5, "y": 0, "z": 0.5 } }),
                ),
                (
                    "og.NavAgent",
                    json!({ "nav": grid, "target": { "x": 6.5, "y": 0, "z": 6.5 }, "seeking": true }),
                ),
            ],
        ),
        spawn(
            e,
            &[
                ("og.Transform", json!({})),
                ("og.GroundCover", json!({ "instances": set })),
            ],
        ),
        spawn(
            e,
            &[
                ("og.Transform", json!({})),
                (
                    "og.Mesh",
                    json!({ "geometry": geometry, "material": material }),
                ),
            ],
        ),
        spawn(
            e,
            &[
                ("og.Transform", json!({})),
                ("og.PathFollower", json!({ "path": path })),
            ],
        ),
        spawn(
            e,
            &[
                ("og.Transform", json!({})),
                ("og.Tilemap", json!({ "map": map })),
            ],
        ),
    ];
    Level {
        entities,
        grid,
        set,
        geometry,
        material,
        path,
        map,
        voxels,
    }
}

/// What a game writes on restart: despawn the level, free what it made,
/// make it again.
fn free_level(e: u32, l: &Level) {
    for &x in &l.entities {
        og_world_despawn(e, x).unwrap();
    }
    crate::og_nav_destroy(e, l.grid as f64).unwrap();
    crate::og_terrain_destroy_instances(e, l.set).unwrap();
    crate::og_render_destroy_geometry(e, l.geometry as f64).unwrap();
    crate::og_render_destroy_material(e, l.material as f64).unwrap();
    crate::og_path_destroy(e, l.path as f64).unwrap();
    crate::og_tilemap_destroy(e, l.map as f64).unwrap();
    crate::og_voxels_destroy(e, l.voxels as f64).unwrap();
}

/// A world that frees its run-time assets and makes them again reads no
/// difference from a fresh start, nav grid included; one that makes them
/// again without freeing holds two of each.
#[test]
fn a_restart_that_frees_what_it_made_reads_as_a_fresh_start() {
    let e = make_engine();
    let mut level = start_level(e);
    tick(e);
    let start = crate::world_snapshot_bytes(e).unwrap();
    let fresh = (
        navs(e),
        live_meshes(e),
        crate::bind::timeline::live_paths(e),
    );
    for _ in 0..3 {
        for _ in 0..5 {
            tick(e);
        }
        free_level(e, &level);
        level = start_level(e);
        tick(e);
        let d = restart_check(e, &start);
        assert!(!d.differs, "{}", told(&d));
        assert_eq!(
            (
                navs(e),
                live_meshes(e),
                crate::bind::timeline::live_paths(e)
            ),
            fresh
        );
        assert_eq!(crate::world_snapshot_bytes(e).unwrap().len(), start.len());
    }
    // Made again without freeing: the old grid is still the world's.
    for &x in &level.entities {
        og_world_despawn(e, x).unwrap();
    }
    start_level(e);
    tick(e);
    let d = restart_check(e, &start);
    assert!(d.differs && !d.records.is_empty(), "{}", told(&d));
    let _ = og_engine_destroy(e);
}

/// An instance set destroyed, the world restored to before the destroy, the
/// set made again on og.WorldRestored (a new handle) and named again: no
/// difference from a fresh start.
#[test]
fn an_instance_set_made_again_after_a_restore_reads_as_the_first() {
    let e = make_engine();
    let set =
        crate::og_terrain_create_instances(e, &wire(json!(instance_bytes(1.0, 2.0)))).unwrap();
    let cover = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.GroundCover", json!({ "instances": set })),
        ],
    );
    tick(e);
    let start = crate::world_snapshot_bytes(e).unwrap();
    let save = crate::og_world_snapshot(e, None).unwrap();
    og_world_despawn(e, cover).unwrap();
    crate::og_terrain_destroy_instances(e, set).unwrap();
    crate::og_world_restore(e, save, None).unwrap();
    // The restored cover names the dead handle and draws nothing.
    tick(e);
    let again =
        crate::og_terrain_create_instances(e, &wire(json!(instance_bytes(1.0, 2.0)))).unwrap();
    assert_ne!(again, set);
    og_world_insert(
        e,
        cover,
        "og.GroundCover".into(),
        Some(&wire(json!({ "instances": again }))),
    )
    .unwrap();
    let d = restart_check(e, &start);
    assert!(!d.differs, "{}", told(&d));
    let _ = og_engine_destroy(e);
}

#[test]
fn a_sprite_graph_made_freed_and_made_again_holds_one() {
    let graph = |e: u32| {
        crate::og_anim_graph(
            e,
            Some(&wire(json!({
                "params": [],
                "motions": { "idle": { "kind": "clip", "clip": "idle" } },
                "layers": [{
                    "name": "base",
                    "entry": "idle",
                    "states": [{ "name": "idle", "motion": "idle" }],
                }],
                "sprite": true,
            }))),
        )
        .unwrap()
    };
    let (e, g) = holds_one(
        graph,
        |e, h| crate::og_anim_destroy_graph(e, h as f64),
        crate::bind::anim::live_graphs,
    );
    crate::og_anim_destroy_graph(e, g as f64).unwrap();
    assert_eq!(crate::bind::anim::live_graphs(e), 0);
    let _ = og_engine_destroy(e);
}

fn live_sounds(world: u32) -> usize {
    let eng = crate::engine::engine(world).unwrap();
    let handles = eng.assets.borrow().sound_handles.clone();
    let link = og_audio::link(world).unwrap();
    let bank = link.bank();
    handles
        .iter()
        .filter(|&&h| h != 0 && bank.get(h).is_some())
        .count()
}

#[test]
fn a_sound_made_freed_and_made_again_holds_one() {
    let beep = |e: u32| {
        crate::og_audio_create_sound(
            e,
            Some(&wire(
                json!({ "rate": 8000, "channels": 1, "samples": vec![0.25f32; 800] }),
            )),
        )
        .unwrap()
    };
    let (e, s) = holds_one(
        beep,
        |e, h| crate::og_audio_destroy_sound(e, h as f64),
        live_sounds,
    );
    let source = spawn(
        e,
        &[
            ("og.Transform", json!({})),
            ("og.AudioSource", json!({ "sound": s })),
        ],
    );
    let refused = crate::og_audio_destroy_sound(e, s as f64).unwrap_err();
    assert!(refused.contains("og.AudioSource"), "{refused}");
    og_world_despawn(e, source).unwrap();
    crate::og_audio_destroy_sound(e, s as f64).unwrap();
    assert_eq!(live_sounds(e), 0);
    let _ = og_engine_destroy(e);
}

#[path = "../../../../../tests/temp.rs"]
pub(crate) mod temp;

struct Files;
impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("{path}: {e}")),
        }
    }
}

fn behaviours(world: u32) -> usize {
    crate::bind::agents::with(world, |m| lock(&m.behaviours).entries.len()).unwrap()
}

/// A delivery pack's navmesh and behaviour go with the pack: loaded,
/// released and loaded again any number of times, the registries hold
/// what one load holds, and a released handle names nothing. A behaviour
/// loaded twice while its pack is open is one handle; each og.nav.load is
/// the caller's copy, which og.nav.destroy frees.
#[test]
fn a_bundle_loaded_released_and_loaded_again_holds_one() {
    let root = temp::TempDir::new("release-holds-one");
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (file, text) in [
        (
            "og-project.json",
            include_str!("../../../../../tests/fixtures/cook-assets/og-project.json"),
        ),
        (
            "src/main.ts",
            include_str!("../../../../../tests/fixtures/cook-assets/src/main.ts"),
        ),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    let write = |file: &str, body: &str| {
        let path = root.join("content/pack").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file,ref}} from '@origingame/engine/author';export default {body};"),
        )
        .unwrap();
    };
    write(
        "floor.ts",
        "file.scene({entities:[{name:'floor',components:{'og.Transform':{position:[0,-0.1,0]},'og.Collider':{size:[8,0.2,8]}}}]})",
    );
    write(
        "navigation.ts",
        "file.navmesh({scene:ref('base/pack/floor'),cellSize:0.2,cellHeight:0.1,bounds:{min:[-4,-2,-4],max:[4,2,4]}})",
    );
    write(
        "guard.ts",
        "file.behaviour({name:'guard',root:{kind:'tree',node:{kind:'action',action:{kind:'wait',seconds:1}}}})",
    );
    std::fs::write(
        root.join("project.ts"),
        "import {defineProject,ref} from '@origingame/engine/author';\
         export default defineProject({name:'release',id:'release',entry:'src/main.ts',\
         packs:[{id:'pack',include:['base/pack/**'],\
         roots:[ref('base/pack/navigation'),ref('base/pack/guard')]}]});",
    )
    .unwrap();
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let e = og_engine_create(game, &wire(json!({ "root": root.to_str().unwrap() }))).unwrap();
    let held = |e: u32| (navs(e), behaviours(e));
    let before = held(e);
    let mut last = (0, 0);
    for _ in 0..5 {
        let pack = crate::og_load_bundle(e, "cooked/delivery/pack".into()).unwrap() as f64;
        assert_eq!(
            crate::og_load_status(e, pack),
            "ready",
            "{:?}",
            crate::og_load_error(e, pack)
        );
        let mesh = crate::og_nav_load(e, "base/pack/navigation".into(), None)
            .unwrap()
            .mesh;
        let guard = crate::og_ai_load(e, "base/pack/guard".into())
            .unwrap()
            .behaviour;
        assert_ne!(
            (mesh, guard),
            last,
            "a released handle is never given again"
        );
        let again = crate::og_ai_load(e, "base/pack/guard".into())
            .unwrap()
            .behaviour;
        assert_eq!(again, guard, "loading it again answers the same handle");
        assert_eq!(held(e), (before.0 + 1, before.1 + 1));
        // Each og.nav.load is the caller's copy: loaded and destroyed any
        // number of times, it holds what one load holds.
        let mut gone = 0;
        for _ in 0..3 {
            let copy = crate::og_nav_load(e, "base/pack/navigation".into(), None)
                .unwrap()
                .mesh;
            assert!(copy != mesh && copy != gone);
            crate::og_nav_destroy(e, copy as f64).unwrap();
            assert!(crate::og_nav_destroy(e, copy as f64).is_err());
            gone = copy;
        }
        assert_eq!(held(e), (before.0 + 1, before.1 + 1));
        // The one a scene bound goes with its bundle.
        let eng = crate::engine::engine(e).unwrap();
        let bound =
            crate::bind::nav::bind_navmesh(&eng, &mut eng.world().unwrap(), "base/pack/navigation")
                .unwrap();
        let refused = crate::og_nav_destroy(e, bound as f64).unwrap_err();
        assert!(refused.contains("a scene bound"), "{refused}");
        crate::og_load_release(e, pack).unwrap();
        let err = crate::og_load_error(e, pack).unwrap_or_default();
        assert!(err.contains("was released"), "{err}");
        assert_eq!(held(e), before);
        let found = crate::og_nav_find_path(
            e,
            Some(&wire(
                json!({ "nav": mesh, "from": [0, 0, 0], "to": [1, 0, 1] }),
            )),
        );
        assert!(found.is_err(), "{found:?}");
        last = (mesh, guard);
    }
    let _ = og_engine_destroy(e);
}
