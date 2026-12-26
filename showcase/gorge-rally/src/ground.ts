// The gorge itself: the cooked terrain under it, the river in it, and what
// grows low on it. The tall trees are the scene's scatter.
import { og, type Entity, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** What the ground is made of (TerrainLayerDesc.surfaceTag). */
export const Surface = { Grass: 1, Rock: 2, Gravel: 3, Track: 4 } as const;
const bit = (...layers: number[]) => layers.reduce((mask, l) => mask | (1 << l), 0);
const MEADOW = 0, ROCK = 1, GRAVEL = 2, TRACK = 3, WOOD = 4, SCREE = 5, RUT = 6;

type Desc = Parameters<typeof og.procgen.surface>[0];
/** Each layer's painted surface: its pattern, metres a repeat and relief. */
const SURFACES: Record<number, { desc: NonNullable<Desc>; tile: number; displacement: number; look?: object }> = {
  [MEADOW]: { desc: { pattern: "soil", seed: 3, color: { r: 0.115, g: 0.098, b: 0.045 }, relief: 0.03 }, tile: 2.2, displacement: 0.03 },
  [ROCK]: { desc: { pattern: "sandstone", seed: 5, color: { r: 0.3, g: 0.225, b: 0.155 }, relief: 0.05, weathering: 0.6 }, tile: 3.5, displacement: 0, look: { triplanar: true } },
  [GRAVEL]: { desc: { pattern: "alluvium", seed: 7, color: { r: 0.25, g: 0.22, b: 0.18 }, relief: 0.045 }, tile: 1.6, displacement: 0.045 },
  [TRACK]: { desc: { pattern: "soil", seed: 9, color: { r: 0.25, g: 0.165, b: 0.095 }, relief: 0.022, weathering: 0.4 }, tile: 1.9, displacement: 0.02 },
  [WOOD]: { desc: { pattern: "soil", seed: 13, color: { r: 0.085, g: 0.058, b: 0.032 }, relief: 0.04 }, tile: 1.8, displacement: 0.04 },
  [SCREE]: { desc: { pattern: "alluvium", seed: 15, color: { r: 0.3, g: 0.23, b: 0.16 }, relief: 0.07 }, tile: 2.6, displacement: 0.07 },
  [RUT]: { desc: { pattern: "soil", seed: 17, color: { r: 0.19, g: 0.12, b: 0.068 }, relief: 0.016 }, tile: 1.5, displacement: 0.015 },
};

export function startGround(world: World): Entity {
  const info = must(og.terrain.load(world, "base/terrain/gorge"));
  for (const [index, s] of Object.entries(SURFACES)) {
    const maps = must(og.procgen.surface({ side: 1024, size: { x: s.tile, y: s.tile }, ...s.desc }));
    const albedo = must(og.load.imagePixels(world, `ground/${index}-albedo`, { width: maps.side, height: maps.side, rgba: maps.albedo, kind: "color" })).texture;
    const normal = must(og.load.imagePixels(world, `ground/${index}-normal`, { width: maps.side, height: maps.side, rgba: maps.normal, kind: "linear" })).texture;
    const layer = must(og.terrain.layer(world, info.data, Number(index)));
    must(og.terrain.setLayer(world, info.data, Number(index), { ...layer, albedo, normal, color: { r: 1, g: 1, b: 1 }, tile: s.tile, displacement: s.displacement, ...s.look }));
  }
  const ground = must(world.spawn({ name: "ground" }));
  must(world.insert(ground, og.Terrain, { data: info.data }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: info.geometry, friction: 1 }));

  const river = must(world.spawn({ name: "river" }));
  must(world.insert(river, og.Water, {}));
  must(world.insert(river, og.TerrainWater, { terrain: ground }));

  const cover = (name: string, common: object) => {
    const e = must(world.spawn({ name: `cover/${name}` }));
    must(world.insert(e, og.GroundCover, { data: info.data, ...common }));
    return e;
  };
  const grass = cover("grass", { layers: bit(MEADOW), waterDepthMax: 0, seed: 2, shadeMax: 0.55, shadeFade: 0.3 });
  must(world.insert(grass, og.CoverBlades, { density: 420, height: 0.5, heightVariation: 0.7, dryness: 0.5, tufts: 0.35 }));
  const wood = cover("wood-grass", { layers: bit(WOOD), waterDepthMax: 0, seed: 5, patchSize: 5, patchThreshold: 0.45 });
  must(world.insert(wood, og.CoverBlades, { density: 170, height: 0.36, heightVariation: 0.7, dryness: 0.25, tufts: 0.5 }));

  const fern = cover("fern", { layers: bit(WOOD), shadeMin: 0.25, waterDepthMax: 0, seed: 7, patchSize: 9, patchThreshold: 0.5, minScale: 0.5, maxScale: 1.1, align: 0.4 });
  must(world.insert(fern, og.CoverModel, { model: must(og.load.gltf(world, "base/models/fern")), density: 0.7 }));

  const stone = must(og.render.standardMaterial(world, { color: { r: 0.27, g: 0.225, b: 0.175 }, roughness: 0.9 }));
  const rocks: [string, number, number, number, number, number, number][] = [
    // name, layers, density, smallest, largest, priority, seed
    ["cobbles", bit(GRAVEL, SCREE), 2.2, 0.1, 0.42, 1, 21],
    ["boulders", bit(GRAVEL, SCREE), 0.022, 0.8, 2.6, 6, 22],
    ["outcrop", bit(MEADOW, WOOD), 0.006, 0.7, 2.4, 5, 23],
  ];
  for (const [name, layers, density, minScale, maxScale, priority, seed] of rocks) {
    const geometry = must(og.render.rockGeometry(world, { seed }));
    const e = cover(name, { layers, seed, priority, minScale, maxScale, scaleSkew: 1.2, scaleJitter: 0.3, tilt: 25, align: 0.7, sink: 0.22, footprint: minScale });
    must(world.insert(e, og.CoverMesh, { geometry, material: stone, density }));
  }
  return ground;
}
