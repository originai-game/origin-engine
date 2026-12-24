//! `geometry-stonework`: a ruined tower house as a game has it, authored
//! as a district's building with stonework, cooked and drawn from its
//! model by clusters; one, and a field of twenty (`@twenty`).
//! `geometry-tower`: a round tower on a footprint of its own, cooked the
//! same way, stairs winding up along its wall round an open middle.

use super::masonry::{TILE, look, meadow, stones};
use crate::registry::{GfxScene, Variant};
use crate::stage::kit;
use glam::{Mat4, Vec3};
use og_cook::runtime::Bundle;
use og_render::RenderScene;

pub(super) const VARIANTS: &[Variant] = &[
    Variant::look("back", |g| {
        look(g, [-9.5, 3.4, -9.0], [0.0, 2.6, 0.0], 50.0)
    }),
    Variant::look("inside", |g| {
        look(g, [-1.4, 1.7, -2.2], [0.5, 1.6, 4.0], 65.0)
    }),
    Variant::look("three", |g| {
        build(g, "stonework", TOWN, 0.0, [3, 1])?;
        look(g, [22.0, 9.0, 34.0], [0.0, 1.0, 0.0], 55.0)
    }),
    Variant::look("five", |g| {
        build(g, "stonework", TOWN, 0.0, [5, 1])?;
        look(g, [22.0, 9.0, 34.0], [0.0, 1.0, 0.0], 55.0)
    }),
    Variant::look("ten", |g| {
        build(g, "stonework", TOWN, 0.0, [5, 2])?;
        look(g, [22.0, 9.0, 34.0], [0.0, 1.0, 0.0], 55.0)
    }),
    Variant::look("advance", |g| {
        build(g, "stonework", TOWN, 0.0, [5, 4])?;
        g.update = Some(advance);
        advance(&mut g.scene, 0);
        Ok(())
    }),
    Variant::look("pan", |g| {
        build(g, "stonework", TOWN, 0.0, [5, 4])?;
        g.update = Some(pan);
        pan(&mut g.scene, 0);
        Ok(())
    }),
    Variant::look("twenty", |g| {
        build(g, "stonework", TOWN, 0.0, [5, 4])?;
        look(g, [22.0, 9.0, 34.0], [0.0, 1.0, 0.0], 55.0)
    }),
];

pub(super) const TOWER_VARIANTS: &[Variant] = &[
    Variant::look("stairs", |g| {
        look(g, [0.0, 1.7, -1.6], [0.0, 2.6, 3.0], 85.0)
    }),
    Variant::look("upper", |g| {
        look(g, [1.5, 5.0, 0.0], [-3.0, 4.6, 0.0], 85.0)
    }),
];

/// Temporary: from one tower in view back to the field of twenty, 240 frames.
fn advance(scene: &mut RenderScene, frame: u32) {
    let t = (frame.saturating_sub(40) as f32 / 240.0).min(1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let c = &mut scene.frame.camera;
    c.position = Vec3::new(19.5, 3.0, 13.0).lerp(Vec3::new(22.0, 9.0, 34.0), t);
    c.target = Vec3::new(26.0, 3.0, 19.5).lerp(Vec3::new(0.0, 1.0, 0.0), t);
    c.projection = og_render::Projection::Perspective {
        fov_y_degrees: 55.0,
    };
    scene.frame.tick = u64::from(frame) as _;
}

/// Temporary: a fast swing over the field and back, up to 6 degrees a frame.
fn pan(scene: &mut RenderScene, frame: u32) {
    let yaw = 100f32.to_radians() * (frame as f32 * std::f32::consts::TAU / 105.0).sin();
    let c = &mut scene.frame.camera;
    c.position = Vec3::new(22.0, 9.0, 34.0);
    let view = Vec3::new(-22.0, -8.0, -34.0);
    c.target = c.position + glam::Quat::from_rotation_y(yaw) * view;
    c.projection = og_render::Projection::Perspective {
        fov_y_degrees: 55.0,
    };
    scene.frame.tick = u64::from(frame) as _;
}

const MATERIALS: &str = "import {file} from '@origingame/engine/author';
const of = (name, labels) => ({name, labels, tile: [TILE, TILE], surface: {color: [1, 1, 1]}});
export default file.materials({materials: [
  of('a-stone', ['stone']), of('b-break', ['break']),
  of('c-mortar', ['mortar', 'floor', 'ceiling', 'terrace', 'roof', 'steps', 'pavement', 'road', 'kerb', 'ground']),
  of('d-rubble', ['rubble']),
  of('e-boards', ['interior', 'stairs', 'rail']),
]});";

const TOWN: &str = "import {file, ref} from '@origingame/engine/author';
const part = (size, length, opening) => ({size, length, opening});
const storey = (slab) => ({height: 3.3, inset: 0, slab});
const flat = {kind: 'flat', angle: 0, upper: 0, rise: 0, overhang: 0, thickness: 0.2, parapet: 0, coping: 0};
export default file.district({
  seed: 11,
  region: {kind: 'along', street: {points: [[0, 0], [0, 12]], width: 4, sidewalk: 1}, depth: 12},
  lots: {width: [12, 12], depth: [12, 12]},
  materials: ref('base/materials'),
  buildings: {density: 1, rules: [{setback: [2.4, 2.4, 2.4], building: {
    foundation: {level: 'lowest', height: 0, plinth: 0, depth: 0.4},
    storeys: [storey(0), storey(0.25), storey(0.25)],
    wall: 1,
    stonework: {
      masonry: {course: 0.31, length: 0.52, vary: 0.7, bed: 0.27, recess: 0.026, ease: 0.014, rough: 0.014,
        relief: 0.01, chip: 0.22, chipSize: 0.075, snap: 0.85, bite: 0.9, tone: 0.34},
      ring: 0.42,
      ruin: {left: 0.2, broken: [
        {x: 0, y: 5.8}, {x: 2, y: 5.2}, {x: 3.6, y: 5.4}, {x: 5.2, y: 6.2}, {x: 7.2, y: 7.4}, {x: 10, y: 8.4},
        {x: 13, y: 7}, {x: 15, y: 4.6}, {x: 18, y: 2.6}, {x: 21, y: 3.4}, {x: 24, y: 5}, {x: 27, y: 6.4}]},
    },
    openings: [
      {width: 1.5, height: 2.55, sill: 0, rise: 0.75, kind: 0, depth: 0.1, dressing: null},
      {width: 0.5, height: 1.2, sill: 1.1, rise: 0.25, kind: 0, depth: 0.1, dressing: null}],
    facades: [
      {parts: [part('fill', 1, null), part('abs', 2.6, 0), part('fill', 1, null)]},
      {parts: [part('fill', 1, null), part('abs', 1.6, 1), part('fill', 1, null)]}],
    uses: [{facade: 1, from: 0, to: 2, sides: 'all'}, {facade: 0, from: 0, to: 0, sides: 'front'}],
    roof: flat,
    steps: {riser: 0, tread: 0.3, margin: 0},
  }}]},
});";

const TOWER: &str = "import {file, ref} from '@origingame/engine/author';
const part = (size, length, opening) => ({size, length, opening});
const storey = (slab) => ({height: 3.3, inset: 0, slab});
const ring = Array.from({length: 32}, (_, i) => {
  const a = Math.PI * 2 * (i - 0.5) / 32;
  return {x: 3.8 * Math.sin(a), y: 5.5 - 3.8 * Math.cos(a)};
});
export default file.district({
  seed: 11,
  region: {kind: 'along', street: {points: [[0, 0], [0, 12]], width: 4, sidewalk: 1}, depth: 12},
  lots: {width: [12, 12], depth: [12, 12]},
  materials: ref('base/materials'),
  buildings: {density: 1, rules: [{setback: [0.5, 0.5, 0.5], building: {
    footprint: ring,
    foundation: {level: 'lowest', height: 0, plinth: 0, depth: 0.4},
    storeys: [storey(0), storey(0.2), storey(0.2)],
    wall: 0.8,
    stonework: {
      masonry: {course: 0.31, length: 0.52, vary: 0.7, bed: 0.27, recess: 0.026, ease: 0.014, rough: 0.014,
        relief: 0.01, chip: 0.22, chipSize: 0.075, snap: 0.85, bite: 0.7, tone: 0.34},
      ring: 0.4,
    },
    openings: [
      {width: 1.3, height: 2.4, sill: 0, rise: 0.65, kind: 0, depth: 0.1, dressing: null},
      {width: 0.9, height: 2.1, sill: 0, rise: 0, kind: 0, depth: 0.1, dressing: null},
      {width: 0.8, height: 1.7, sill: 0.9, rise: 0.4, kind: 0, depth: 0.1, dressing: null}],
    facades: [
      {parts: [part('fill', 1, null), part('abs', 2.2, 0), part('fill', 1, null)]},
      {parts: [part('fill', 1, null), ...Array(5).fill([part('abs', 1.6, 2), part('fill', 1, null)]).flat()]}],
    uses: [{facade: 1, from: 1, to: 2, sides: 'all'}, {facade: 0, from: 0, to: 0, sides: 'front'}],
    roof: {kind: 'flat', angle: 0, upper: 0, rise: 0, overhang: 0, thickness: 0.2, parapet: 0, coping: 0},
    interior: {rooms: [1], partition: 0.12, door: 1, loops: 0, furnish: [],
      stairs: {room: 0, width: 0.95, riser: 0.19, tread: 0.27, spiral: {newel: 1.9, open: true}}},
    steps: {riser: 0, tread: 0.3, margin: 0},
  }}]},
});";

pub(super) fn tower(g: &mut GfxScene) -> Result<(), String> {
    build(g, "tower", TOWER, 0.05, [1, 1])?;
    look(g, [15.0, 3.2, 7.8], [0.0, 4.6, 0.0], 48.0)
}

pub(super) fn stonework(g: &mut GfxScene) -> Result<(), String> {
    build(g, "stonework", TOWN, 0.0, [1, 1])?;
    look(g, [10.8, 2.3, 5.6], [0.2, 2.7, 0.0], 48.0)
}

/// A field of `across` by `deep` of `town`'s house, cooked as `name`, its
/// ground floor `up` metres over the turf.
fn build(
    g: &mut GfxScene,
    name: &str,
    town: &str,
    up: f32,
    [across, deep]: [u32; 2],
) -> Result<(), String> {
    let materials = MATERIALS.replace("TILE", &TILE.to_string());
    let root = crate::stage::assets::cook(
        name,
        [
            ("content/materials.ts".into(), materials.into_bytes()),
            ("content/town.ts".into(), town.into()),
        ],
    )?;
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let town = bundle.load_scene("base/town").map_err(|e| e.to_string())?;
    let models = || town.entities.iter().filter_map(|e| e.instance.as_deref());
    let house = models()
        .filter(|m| m.contains("#building-"))
        .find_map(|m| m.strip_suffix("#storey-0"))
        .ok_or("no lot took the tower house")?;
    let mut scene = RenderScene::new();
    let [worn, fresh, mortar, soil] = stones(&mut scene)?;
    let boards = kit::surface_tinted(&mut scene, "planks", [0.62, 0.55, 0.46]);
    let mut parts = Vec::new();
    // Each of the house's storeys is a model.
    for m in models().filter(|m| {
        m.strip_prefix(house)
            .is_some_and(|m| m.starts_with("#storey-"))
    }) {
        let model = bundle.load_model(m).map_err(|e| e.to_string())?;
        let added = model.add_to(&mut scene, &[]).parts;
        for (p, (mesh, _, own)) in model.primitives.iter().zip(added) {
            let look = match model.materials[p.material].name.as_str() {
                "a-stone" => worn,
                "b-break" => fresh,
                "c-mortar" => mortar,
                "d-rubble" => soil,
                "e-boards" => boards,
                other => return Err(format!("{m} is made of {other:?}")),
            };
            // Temporary (`OG_TMP_MESH=shared|unshared`): the towers by whole
            // meshes, the same triangles, corners shared or each its own.
            let mode = std::env::var("OG_TMP_MESH").unwrap_or_default();
            if mode == "shared" || mode == "unshared" {
                let mut d = scene.mesh(mesh).expect("just added").clone();
                d.generate_tangents();
                if mode == "unshared" {
                    d.vertices = d.indices.iter().map(|&i| d.vertices[i as usize]).collect();
                    d.indices = (0..d.indices.len() as u32).collect();
                }
                let mesh = scene.add_mesh(d);
                parts.push((mesh, look, own));
                continue;
            }
            if !scene.meshlet_drawable(mesh, look) {
                return Err(format!("a part of {m} has no clusters to draw"));
            }
            parts.push((mesh, look, own));
        }
    }
    for i in 0..across * deep {
        let at = |i: u32, n: u32| (i as f32 - (n - 1) as f32 / 2.0) * 13.0;
        let place =
            Mat4::from_translation(Vec3::new(at(i % across, across), up, at(i / across, deep)));
        for &(mesh, look, own) in &parts {
            scene.add_instance(mesh, look, place * own);
        }
    }
    meadow(&mut scene, 48.0);
    g.scene = scene;
    Ok(())
}
