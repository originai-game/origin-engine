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
  const grass = cover("grass", { layers: bit(MEADOW), waterDepthMax: 0, seed: 2, shadeMax: 0.55, shadeFade: 0.3 });
  must(world.insert(grass, og.CoverBlades, { density: 420, height: 0.5, heightVariation: 0.7, dryness: 0.5, tufts: 0.35 }));
  const wood = cover("wood-grass", { layers: bit(WOOD), waterDepthMax: 0, seed: 5, patchSize: 5, patchThreshold: 0.45 });
  must(world.insert(wood, og.CoverBlades, { density: 170, height: 0.36, heightVariation: 0.7, dryness: 0.25, tufts: 0.5 }));

  const fern = cover("fern", { layers: bit(WOOD), shadeMin: 0.25, waterDepthMax: 0, seed: 7, patchSize: 9, patchThreshold: 0.5, minScale: 0.5, maxScale: 1.1, align: 0.4 });
  must(world.insert(fern, og.CoverModel, { model: must(og.load.gltf(world, "base/models/fern")), density: 0.7 }));

  // The river's banks, in drifts over ground left bare: butterbur, sedge and low rosettes out on the cobbles, nettles and
  // willowherb standing where they meet the grass. A field's herbs share its picture, a clump each: the ground's far look holds 8 covers.
  type Herb = Parameters<typeof og.procgen.herbCards>[0];
  const herbs = (name: string, where: object, kinds: Herb[], field: object) => {
    const each = kinds.map((k) => must(og.procgen.herbCards({ variants: 3, ...k }))), { width, height } = each[0]!, row = width * 4;
    const rgba = new Uint8Array(row * height * each.length);
    each.forEach((e, k) => { for (let y = 0; y < height; y++) rgba.set(e.rgba.subarray(y * row, (y + 1) * row), (y * each.length + k) * row); });
    const texture = must(og.load.imagePixels(world, `herbs/${name}`, { ...each[0]!, width: width * each.length, rgba })).texture;
    must(world.insert(cover(`bank-${name}`, where), og.CoverBlades, { texture, variants: 3 * each.length, variantByClump: each.length > 1, crossed: true, curve: 0.3, lean: 0.3, stiffness: 0.7, heightVariation: 0.5, dryness: 0, ...field }));
  };
  const butterbur = { seed: 3, leaves: 7, leafLength: 0.7, leafWidth: 1.1, droop: 0.5, outline: { teeth: 14, toothDepth: 0.1, tip: 0, base: 0 } };
  const creeping = { seed: 5, leaves: 34, leafLength: 0.24, leafWidth: 0.95, droop: 0.3, outline: { teeth: 0, tip: 0, base: 0.2, widest: 0.6 } };
  const silverweed = { seed: 7, leaves: 14, leafLength: 0.85, leafWidth: 0.5, droop: 0.7, outline: { lobes: 7, lobeDepth: 0.8, lobeRound: 0.3, teeth: 0, veinAngle: 60 } };
  const nettle = { seed: 9, stems: 4, leaves: 44, leafLength: 0.32, leafWidth: 0.6, droop: 0.7, outline: { teeth: 12, toothDepth: 0.25, tip: 0.8, base: 0 } };
  const willowherb = { seed: 11, stems: 4, leaves: 64, leafLength: 0.34, leafWidth: 0.22, droop: 0.6, outline: { teeth: 0, tip: 0.8, base: 0.6 } };
  const BEACH = bit(MEADOW, GRAVEL);
  herbs("butterbur", { layers: BEACH, waterDepthMin: -1.7, waterDepthMax: -0.3, waterDepthFade: 0.3, patchSize: 5, patchThreshold: 0.62, seed: 31 }, [butterbur],
    { density: 10, height: 0.42, width: 0.48, clumpSize: 1.4, baseColor: { r: 0.045, g: 0.08, b: 0.025 }, tipColor: { r: 0.15, g: 0.235, b: 0.07 } });
  herbs("low", { layers: BEACH, waterDepthMin: -2, waterDepthMax: -0.15, waterDepthFade: 0.25, patchSize: 2.6, patchThreshold: 0.6, seed: 33 }, [creeping, silverweed],
    { density: 24, height: 0.22, width: 0.27, clumpSize: 0.8, baseColor: { r: 0.05, g: 0.08, b: 0.025 }, tipColor: { r: 0.18, g: 0.265, b: 0.075 } });
  herbs("tall", { layers: BEACH, waterDepthMin: -2.9, waterDepthMax: -0.65, waterDepthFade: 0.4, patchSize: 6, patchThreshold: 0.57, seed: 37 }, [nettle, willowherb],
    { density: 12, height: 0.8, width: 0.5, clumpSize: 1.8, baseColor: { r: 0.045, g: 0.075, b: 0.02 }, tipColor: { r: 0.155, g: 0.235, b: 0.06 } });
  const sedge = cover("bank-sedge", { layers: BEACH, waterDepthMin: -0.9, waterDepthMax: -0.08, waterDepthFade: 0.2, patchSize: 2.6, patchThreshold: 0.6, seed: 41 });
  must(world.insert(sedge, og.CoverBlades, { density: 420, height: 0.46, width: 0.007, dryness: 0.12, tufts: 0.6, clumpSize: 0.7, baseColor: { r: 0.04, g: 0.065, b: 0.018 }, tipColor: { r: 0.16, g: 0.24, b: 0.055 } }));

  // Gravel shows through the road by its fords: nothing grows there, where the wheels go.
  const stations = must(og.terrain.roads(world, info.data))[0]!.stations, fords = stations.filter((s) => s.crossing === "ford");
  for (let i = 0; i + 6 < stations.length; i += 6) {
    const a = stations[i]!, b = stations[i + 6]!, p = a.position, q = b.position;
    if (!fords.some((f) => Math.abs(f.distance - a.distance) < 45)) continue;
    const clear = must(world.spawn({ name: `road/clear/${i}`, position: { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2, z: (p.z + q.z) / 2 }, quaternion: og.transform.lookAt(p, q) }));
    must(world.insert(clear, og.CoverClearing, { size: { x: 6, y: 4, z: b.distance - a.distance + 1 } }));
  }

  const geometry = must(og.render.rockGeometry(world, { seed: 21 }));
  const material = must(og.render.standardMaterial(world, { color: { r: 0.27, g: 0.225, b: 0.175 }, roughness: 0.9 }));
  const cobbles = cover("cobbles", { layers: bit(GRAVEL, SCREE, TALUS), seed: 21, minScale: 0.1, maxScale: 0.42, scaleSkew: 1.2, scaleJitter: 0.3, tilt: 25, align: 0.7, sink: 0.22 });
  must(world.insert(cobbles, og.CoverMesh, { geometry, material, density: 2.2 }));
  return ground;
}
