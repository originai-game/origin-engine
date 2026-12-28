import { og, type CoverBlades, type GroundCover, type Quaternion, type TerrainData, type Texture, type Vector3, type World } from "@origingame/engine";
import { type Crop, LOTS, PATHS, SIZE, crop, fields, inGarden, lotPoint, lotY, must } from "../lib/land.ts";
import { chimney } from "../lib/house.ts";
import { HOUSES } from "../lib/houses.ts";

/** Where the visitor comes in, on the lane below the village. */
export const START = { x: PATHS[0]![16]!.x, z: PATHS[0]![16]!.y };
const ORIGIN = { x: 0, y: 0, z: 0 };

export const valleyOf = (world: World): TerrainData => must(og.terrain.load(world, "base/terrain/valley")).data;
export const groundY = (world: World, x: number, z: number) => must(og.terrain.sample(world, { data: valleyOf(world), x, z })).height;

/** A picture over the valley, two texels a metre, of how thick something grows: 0 to 1. */
function density(world: World, name: string, at: (x: number, z: number) => number): Texture {
  const n = SIZE * 2, rgba = new Uint8Array(n * n * 4);
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const o = (j * n + i) * 4;
    rgba[o] = Math.round(255 * Math.min(1, Math.max(0, at((i + 0.5) / 2 - SIZE / 2, (j + 0.5) / 2 - SIZE / 2)))); rgba[o + 3] = 255;
  }
  return must(og.load.imagePixels(world, name, { width: n, height: n, rgba, kind: "linear" })).texture;
}

function cover(world: World, name: string, rules: Partial<GroundCover>, blades?: Partial<CoverBlades>) {
  const entity = must(world.spawn({ name, position: ORIGIN }));
  must(world.insert(entity, og.GroundCover, { data: valleyOf(world), ...rules }));
  if (blades) must(world.insert(entity, og.CoverBlades, blades));
}

export function buildLand(world: World) {
  must(og.render.applyQuality(world, "high"));
  const info = must(og.terrain.load(world, "base/terrain/valley"));
  const terrain = must(world.spawn({ name: "terrain", position: ORIGIN }));
  must(world.insert(terrain, og.Terrain, { data: info.data }));
  must(world.insert(terrain, og.Collider, { shape: "heightfield", mesh: info.geometry }));
  const ranges = must(world.spawn({ name: "ranges", position: ORIGIN }));
  must(world.insert(ranges, og.Terrain, { data: must(og.terrain.load(world, "base/terrain/ranges")).data }));
  const far = must(world.spawn({ name: "far-woods", position: ORIGIN }));
  must(world.insert(far, og.GroundCover, { data: must(og.terrain.load(world, "base/terrain/ranges")).data, layers: 1, hueVariation: 0.25, colorVariation: 0.35, minScale: 0.8, maxScale: 1.5, seed: 11 }));
  must(world.insert(far, og.CoverModel, { model: must(og.load.gltf(world, "base/models/pine")), density: 0.012 }));
  const water = must(world.spawn({ name: "stream", position: ORIGIN }));
  must(world.insert(water, og.Water, {}));
  must(world.insert(water, og.TerrainWater, { terrain }));
  must(world.instantiate(must(og.load.scene(world, "base/scatter/valley")), { name: "dressing", position: ORIGIN }));

  grow(world);
  settle(world);
  light(world);
}

function grow(world: World) {
  const open = density(world, "cover/open", (x, z) => (inGarden(x, z, 0.2) || crop(x, z) ? 0 : 1));
  const rice = density(world, "cover/rice", (x, z) => (fields(x, z) > 0.5 && crop(x, z) === "rice" ? 1 : 0));
  const bearing = (kind: Crop) => density(world, `cover/${kind}`, (x, z) => (fields(x, z) > 0.5 && crop(x, z) === kind ? 1 : 0));
  // The meadow and the wood's floor, each with its own plants.
  cover(world, "meadow", { layers: 1, roadMin: 0.05, waterDepthMax: 0, slopeMax: 50, densityMap: open, seed: 2 });
  cover(world, "wood-floor", { layers: 2, roadMin: 0.3, waterDepthMax: 0, slopeMax: 50, seed: 3 });
  // Autumn grass filling between the meadow's plants, long on the banks and the field walls.
  cover(world, "grass", { layers: 1, roadMin: -0.35, roadFade: 0.5, waterDepthMax: -0.1, slopeMax: 62, shadeMax: 0.7, densityMap: open, seed: 5 },
    { density: 900, height: 0.34, heightVariation: 0.7, width: 0.009, curve: 0.65, lean: 0.4, clumpSize: 0.7, tufts: 0.2, dryness: 0.45, baseColor: { r: 0.05, g: 0.07, b: 0.02 }, tipColor: { r: 0.25, g: 0.27, b: 0.08 }, dryColor: { r: 0.42, g: 0.35, b: 0.17 } });
  // Ripe rice, bent over by its ears; what the sickle left; winter greens.
  cover(world, "rice", { layers: 0, densityMap: rice, roadMin: 0.4, seed: 7 },
    { density: 420, height: 0.8, heightVariation: 0.25, width: 0.013, curve: 0.85, lean: 0.35, clumpSize: 0.26, clumpLean: 0.4, tufts: 0.35, dryness: 0.25, baseColor: { r: 0.55, g: 0.46, b: 0.15 }, tipColor: { r: 0.95, g: 0.74, b: 0.28 }, dryColor: { r: 0.95, g: 0.72, b: 0.32 }, translucency: 0.8, stiffness: 0.55 });
  const ears = must(world.spawn({ name: "ears", position: ORIGIN }));
  must(world.insert(ears, og.GroundCover, { data: valleyOf(world), layers: 0, densityMap: rice, roadMin: 0.5, minScale: 0.85, maxScale: 1.15, seed: 7 }));
  must(world.insert(ears, og.CoverModel, { model: must(og.load.gltf(world, "base/models/ears")), density: 11 }));
  cover(world, "stubble", { layers: 0, densityMap: bearing("stubble"), roadMin: 0.4, seed: 8 },
    { density: 330, height: 0.17, heightVariation: 0.3, width: 0.011, curve: 0.1, lean: 0.12, clumpSize: 0.27, clumpLean: 0.2, tufts: 0.88, dryness: 0.6, baseColor: { r: 0.25, g: 0.17, b: 0.07 }, tipColor: { r: 0.52, g: 0.39, b: 0.18 }, stiffness: 1, flutter: 0, tipWidth: 0.7 });
  cover(world, "greens", { layers: 0, densityMap: bearing("greens"), roadMin: 0.4, seed: 9 },
    { density: 260, height: 0.27, heightVariation: 0.4, width: 0.055, curve: 0.75, lean: 0.5, clumpSize: 0.36, clumpLean: 0.9, tufts: 0.75, tipWidth: 0.45, dryness: 0, baseColor: { r: 0.03, g: 0.08, b: 0.015 }, tipColor: { r: 0.09, g: 0.22, b: 0.04 } });
}

function place(world: World, asset: string, name: string, position: Vector3, quaternion: Quaternion) {
  return must(world.instantiate(must(og.load.gltf(world, asset)), { name, position, quaternion }));
}

function settle(world: World) {
  for (const lot of LOTS) {
    const y = lotY(lot), yaw = lot.yaw * Math.PI / 180, spec = HOUSES[lot.model]!;
    place(world, `base/models/${lot.model}`, lot.id, { x: lot.x, y, z: lot.z }, og.transform.fromHeading(yaw));
    if (["h2", "h4", "h6", "h9", "h11"].includes(lot.id)) {
      const [side, up, out] = chimney(spec), p = lotPoint(lot, side, out);
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/hearth-smoke")), position: { x: p.x, y: y + up + 0.2, z: p.z } }));
    }
  }
  for (const [id, side] of [["h2", -3.4], ["h7", -3.2], ["h11", -3]] as const) {
    const lot = LOTS.find((l) => l.id === id)!, p = lotPoint(lot, side, 3.1);
    place(world, "base/models/washing", `${id}-washing`, { x: p.x, y: lotY(lot), z: p.z }, og.transform.fromHeading((lot.yaw + 4) * Math.PI / 180));
  }
}

function light(world: World) {
  // Half past four in late autumn: a low warm sun over the western slope's shoulder.
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt(ORIGIN, { x: 0.7, y: -0.5, z: -0.6 }) }));
  must(world.insert(sun, og.DirectionalLight, { intensity: 1, shadowDistance: 240, angularRadius: 0.35 }));
  Object.assign(must(world.resource(og.Sky)), { haze: 1.6, altitude: 600 });
  Object.assign(must(world.resource(og.Clouds)), { lowCoverage: 0.22, lowMix: 0, highCoverage: 0.45, highOpacity: 0.4, seed: 5 });
  Object.assign(must(world.resource(og.Wind)), { direction: { x: 0.75, y: 0, z: -0.65 }, speed: 2.2, gust: 0.6 });
  Object.assign(must(world.resource(og.PostEffects)), { contrast: 0.12, vibrance: 0.12, temperature: 0.05, sharpen: 0.1 });
  Object.assign(must(world.resource(og.RenderSettings)), { autoExposure: true, bloom: true, lodBias: 1.6, bloomIntensity: 0.06, exposure: 1.75, agxContrast: 1.3, agxSaturation: 1.2 });
  // The evening's haze gathering over the stream.
  Object.assign(must(world.resource(og.Fog)), { enabled: true, density: 0.00008, heightDensity: 0.0008, height: 18, falloff: 0.045, anisotropy: 0.55, patches: 0.4, patchSize: 60, sky: 0.2 });
}
