// The gorge itself: the cooked terrain under it, the river in it, and what
// grows and lies low on it. The trees and boulders are the scene's scatter.
import { og, type Entity, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** What the ground is made of (TerrainLayerDesc.surfaceTag). */
export const Surface = { Grass: 1, Rock: 2, Gravel: 3, Track: 4 } as const;
const bit = (...layers: number[]) => layers.reduce((mask, l) => mask | (1 << l), 0);
const MEADOW = 0, ROCK = 1, GRAVEL = 2, TRACK = 3, WOOD = 4, SCREE = 5, RUT = 6, MUD = 7, TALUS = 8;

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
  [MUD]: { desc: { pattern: "soil", seed: 19, color: { r: 0.1, g: 0.066, b: 0.038 }, relief: 0.03 }, tile: 1.7, displacement: 0.03, look: { roughness: 0.55 } },
  [TALUS]: { desc: { pattern: "alluvium", seed: 23, color: { r: 0.27, g: 0.21, b: 0.15 }, relief: 0.16 }, tile: 5.2, displacement: 0.14 },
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
  const grass = cover("grass", { layers: bit(MEADOW), waterDepthMax: -3, waterDepthFade: 0.8, seed: 2, shadeMax: 0.55, shadeFade: 0.3 });
  must(world.insert(grass, og.CoverBlades, { density: 420, height: 0.5, heightVariation: 0.7, dryness: 0.5, tufts: 0.35 }));
  const wood = cover("wood-grass", { layers: bit(WOOD), waterDepthMax: 0, seed: 5, patchSize: 5, patchThreshold: 0.45 });
  must(world.insert(wood, og.CoverBlades, { density: 170, height: 0.36, heightVariation: 0.7, dryness: 0.25, tufts: 0.5 }));

  const fern = cover("fern", { layers: bit(WOOD), shadeMin: 0.25, waterDepthMax: 0, seed: 7, patchSize: 9, patchThreshold: 0.5, minScale: 0.5, maxScale: 1.1, align: 0.4 });
  must(world.insert(fern, og.CoverModel, { model: must(og.load.gltf(world, "base/models/fern")), density: 0.7 }));

  // The river's banks, closed over in bands by height above the water: sedge at its edge, herbs over that, taller ones up to the wood.
  const BANK = bit(MEADOW, GRAVEL, WOOD);
  const herbs = (name: string, desc: Parameters<typeof og.procgen.herbCards>[0]) => must(og.load.imagePixels(world, `herbs/${name}`, must(og.procgen.herbCards(desc)))).texture;
  const green = { baseColor: { r: 0.055, g: 0.1, b: 0.018 }, tipColor: { r: 0.1, g: 0.17, b: 0.032 }, dryness: 0, curve: 0.35, lean: 0.35, stiffness: 0.7, crossed: true, variants: 6 };
  const sedge = cover("bank-sedge", { layers: BANK, waterDepthMin: -0.75, waterDepthMax: -0.1, waterDepthFade: 0.25, patchSize: 1.6, patchThreshold: 0.4, seed: 31 });
  must(world.insert(sedge, og.CoverBlades, { density: 480, height: 0.46, width: 0.007, dryness: 0.15, tufts: 0.45, clumpSize: 0.6, baseColor: { r: 0.03, g: 0.05, b: 0.01 }, tipColor: { r: 0.09, g: 0.14, b: 0.02 } }));
  const low = cover("bank-low", { layers: BANK, waterDepthMin: -3.5, waterDepthMax: -0.45, waterDepthFade: 0.6, seed: 37 });
  must(world.insert(low, og.CoverBlades, { ...green, texture: herbs("low", { seed: 3, leaves: 18, leafLength: 0.6, leafWidth: 0.7, droop: 0.8 }), density: 34, height: 0.24, width: 0.26, heightVariation: 0.45, clumpSize: 0.8 }));
  const tall = cover("bank-tall", { layers: BANK, waterDepthMin: -3.5, waterDepthMax: -0.9, waterDepthFade: 0.8, patchSize: 3, patchThreshold: 0.45, seed: 41 });
  must(world.insert(tall, og.CoverBlades, { ...green, texture: herbs("tall", { seed: 11, leaves: 20, leafLength: 0.42, leafWidth: 0.42 }), density: 8, height: 0.6, width: 0.44, heightVariation: 0.5, clumpSize: 1.2 }));

  const geometry = must(og.render.rockGeometry(world, { seed: 21 }));
  const material = must(og.render.standardMaterial(world, { color: { r: 0.27, g: 0.225, b: 0.175 }, roughness: 0.9 }));
  const cobbles = cover("cobbles", { layers: bit(GRAVEL, SCREE, TALUS), seed: 21, minScale: 0.1, maxScale: 0.42, scaleSkew: 1.2, scaleJitter: 0.3, tilt: 25, align: 0.7, sink: 0.22 });
  must(world.insert(cobbles, og.CoverMesh, { geometry, material, density: 2.2 }));
  return ground;
}
