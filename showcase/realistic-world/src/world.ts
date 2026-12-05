// The island and what grows on it, the sea round it and the sky over it.
import { og, type Entity, type GroundCover, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { TERRAIN } from "./views.ts";

/** The terrain's layers, as content/terrain/island.ts paints them. */
export const LAYER = { meadow: 0, wood: 1, rock: 2, scree: 3, sand: 4, wetSand: 5, snow: 6, alpine: 7, gravel: 8 } as const;
const bit = (...layers: number[]) => layers.reduce((m, l) => m | (1 << l), 0);

export function spawnWorld(world: World): Entity {
  const info = must(og.terrain.load(world, TERRAIN));
  const terrain = must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } }));
  must(world.insert(terrain, og.Terrain, { data: info.data, horizonShadows: true, displacementDistance: 0, moisturePatches: 0.25, moisturePatchSize: 160 }));
  must(world.insert(terrain, og.Collider, { shape: "heightfield", mesh: info.geometry, friction: 1 }));

  // The sea round the island, over the terrain as its seabed, and its rivers and lakes.
  const water = must(world.spawn({ name: "water" }));
  must(world.insert(water, og.Water, {}));
  must(world.insert(water, og.TerrainWater, { terrain }));
  must(world.insert(water, og.Sea, { seabed: terrain, choppiness: 0.7, swellHeight: 0.8, swellPeriod: 10, swellDirection: { x: 0.3, y: 1 } }));

  const cover = (name: string, ground: Partial<GroundCover>, form: (e: Entity) => void) => {
    const e = must(world.spawn({ name }));
    must(world.insert(e, og.GroundCover, { data: info.data, ...ground }));
    form(e);
    return e;
  };
  // Eight covers, the most a terrain's placement holds. Trees first: their
  // canopy shades what grows after them. Nothing woody grows where the
  // sea's swell reaches (2 m over its resting level).
  const dry = { waterDepthMax: -2 };
  cover("spruces", { layers: bit(LAYER.wood), priority: 10, seed: 3, footprint: 2.2, minScale: 0.55, maxScale: 1.25, scaleSkew: 0.6, tilt: 3, colorVariation: 0.25, hueVariation: 0.15, ...dry },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/trees/spruce")), density: 0.01, sway: 0.6 })));
  cover("pines", { layers: bit(LAYER.wood, LAYER.alpine), priority: 9, seed: 4, footprint: 2.5, minScale: 0.6, maxScale: 1.2, scaleSkew: 0.4, tilt: 4, patchSize: 90, patchThreshold: 0.45, colorVariation: 0.25, hueVariation: 0.15, ...dry },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/trees/pine")), density: 0.005, sway: 0.6 })));
  cover("birches", { layers: bit(LAYER.meadow, LAYER.gravel), priority: 8, seed: 5, footprint: 2, minScale: 0.7, maxScale: 1.15, tilt: 5, patchSize: 60, patchThreshold: 0.62, moistureMin: 0.6, colorVariation: 0.3, hueVariation: 0.2, ...dry },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/trees/birch")), density: 0.006, sway: 0.5 })));
  cover("boulders", { layers: bit(LAYER.scree, LAYER.rock, LAYER.alpine, LAYER.meadow), priority: 6, seed: 7, footprint: 2, minScale: 0.25, maxScale: 1.1, scaleSkew: 1, sink: 0.15, align: 0.6, patchSize: 40, patchThreshold: 0.45 },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/rocks/namaqualand-boulder-02")), density: 0.003, sway: 0 })));
  cover("mossy-stones", { layers: bit(LAYER.wood, LAYER.meadow), priority: 5, seed: 8, footprint: 1, minScale: 0.4, maxScale: 1, sink: 0.2, align: 0.7, patchSize: 30, patchThreshold: 0.6 },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/rocks/rock-moss-set-02")), density: 0.004, sway: 0 })));
  cover("ferns", { layers: bit(LAYER.wood), priority: 2, seed: 9, shadeMin: 0.3, shadeFade: 0.2, minScale: 0.6, maxScale: 1.2, patchSize: 12, patchThreshold: 0.35 },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/plants/fern-scan")), density: 0.5, sway: 0.6 })));
  cover("flowers", { layers: bit(LAYER.meadow), priority: 1, seed: 11, shadeMax: 0.4, minScale: 0.7, maxScale: 1.2, patchSize: 9, patchThreshold: 0.55 },
    (e) => must(world.insert(e, og.CoverModel, { model: must(og.load.gltf(world, "base/models/plants/daisy")), density: 1.2, sway: 1 })));
  // Grass over the meadows and the alpine turf, thinning under the wood.
  cover("grass", { layers: bit(LAYER.meadow, LAYER.alpine), seed: 12, shadeMax: 0.75, shadeFade: 0.25 },
    (e) => must(world.insert(e, og.CoverBlades, { density: 450, height: 0.45, heightVariation: 0.7, dryness: 0.3, tufts: 0.2, clumpSize: 1 })));

  return terrain;
}

/** The sky over it: the sun, clouds in layers and the wind (the clock is src/climate.ts's). */
export function spawnSky(world: World) {
  const sun = must(world.spawn({ name: "sun" }));
  must(world.insert(sun, og.DirectionalLight, { castShadow: true, shadowDistance: 160 }));
  const clouds = must(world.resource(og.Clouds));
  clouds.enabled = true;
  const wind = must(world.resource(og.Wind));
  wind.speed = 4;
  wind.direction = { x: 0.8, y: 0, z: 0.6 };
  const settings = must(world.resource(og.RenderSettings));
  settings.sky = true;
}
