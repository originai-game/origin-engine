//! `geometry-stonework`: a ruined tower house as a game has it, authored
//! as a district's building with stonework, cooked and drawn from its
//! model by clusters; one, and a field of twenty (`@twenty`).

use super::masonry::{TILE, look, meadow, stones};
use crate::registry::{GfxScene, Variant};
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
    Variant::look("twenty", |g| {
        build(g, 5, 4)?;
        look(g, [22.0, 9.0, 34.0], [0.0, 1.0, 0.0], 55.0)
    }),
];

const MATERIALS: &str = "import {file} from '@origingame/engine/author';
const of = (name, labels) => ({name, labels, tile: [TILE, TILE], surface: {color: [1, 1, 1]}});
export default file.materials({materials: [
  of('a-stone', ['stone']), of('b-break', ['break']),
  of('c-mortar', ['mortar', 'floor', 'ceiling', 'terrace', 'roof', 'steps', 'pavement', 'road', 'kerb', 'ground']),
  of('d-rubble', ['rubble']),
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

pub(super) fn stonework(g: &mut GfxScene) -> Result<(), String> {
    build(g, 1, 1)?;
    look(g, [10.8, 2.3, 5.6], [0.2, 2.7, 0.0], 48.0)
}

/// A field of `across` by `deep` of the tower house.
fn build(g: &mut GfxScene, across: u32, deep: u32) -> Result<(), String> {
    static MADE: std::sync::OnceLock<Result<std::path::PathBuf, String>> =
        std::sync::OnceLock::new();
    let root = MADE
        .get_or_init(|| {
            let materials = MATERIALS.replace("TILE", &TILE.to_string());
            crate::stage::assets::cook(
                "stonework",
                [
                    ("content/materials.ts".into(), materials.into_bytes()),
                    ("content/town.ts".into(), TOWN.into()),
                ],
            )
        })
        .clone()?;
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let town = bundle.load_scene("base/town").map_err(|e| e.to_string())?;
    let house = (town.entities.iter().filter_map(|e| e.instance.as_deref()))
        .find(|m| m.contains("#building-") && m.contains("#storey-0"))
        .ok_or("no lot took the tower house")?;
    let model = bundle.load_model(house).map_err(|e| e.to_string())?;
    let mut scene = RenderScene::new();
    let looks = stones(&mut scene)?;
    let parts = model.add_to(&mut scene, &[]).parts;
    for i in 0..across * deep {
        let at = |i: u32, n: u32| (i as f32 - (n - 1) as f32 / 2.0) * 13.0;
        let place =
            Mat4::from_translation(Vec3::new(at(i % across, across), 0.0, at(i / across, deep)));
        for (k, &(mesh, _, own)) in parts.iter().enumerate() {
            if !scene.meshlet_drawable(mesh, looks[k]) {
                return Err(format!(
                    "part {k} of the cooked tower has no clusters to draw"
                ));
            }
            scene.add_instance(mesh, looks[k], place * own);
        }
    }
    meadow(&mut scene, 48.0);
    g.scene = scene;
    Ok(())
}
