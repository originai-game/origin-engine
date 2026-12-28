// The valley's floor and what grows and lies low on it, the mountains round it,
// and its waters. The trees and boulders are the scene's scatter.
import { og, type Entity, type Geometry, type World } from "@origingame/engine";
import { MOUNTAINS } from "../lib/route.ts";
import { STAGE } from "../lib/stage.ts";
import { course, headingAt, pointAt } from "./course.ts";
import { must } from "./must.ts";
import { startWaters } from "./waters.ts";

/** What the ground is made of (TerrainLayerDesc.surfaceTag). */
export const Surface = { Grass: 1, Rock: 2, Gravel: 3, Track: 4, Mud: 5, Snow: 6, Slush: 7 } as const;
const bit = (...layers: number[]) => layers.reduce((mask, l) => mask | (1 << l), 0);
const TUSSOCK = 0, COBBLE = 2, TRACK = 3, WOOD = 4, SCREE = 5, LOOSE = 8, FIRN = 9, THAW = 10, HEAP = 13, CROWN = 14, SHINGLE = 15;

export function startGround(world: World): Entity {
  const info = must(og.terrain.load(world, "base/terrain/valley"));
  const ground = must(world.spawn({ name: "ground" }));
  must(world.insert(ground, og.Terrain, { data: info.data }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: info.geometry, friction: 1 }));

  // The mountains stand round it, their ground sunk out of sight where the valley's lies.
  const far = must(world.spawn({ name: "mountains", position: { x: MOUNTAINS.at.x, y: 0, z: MOUNTAINS.at.z } }));
  must(world.insert(far, og.Terrain, { data: must(og.terrain.load(world, "base/terrain/mountains")).data }));

  startWaters(world);

  const grows = must(og.load.texture(world, "base/ground/grows"));
  const cover = (name: string, common: object) => {
    const e = must(world.spawn({ name: `cover/${name}` }));
    must(world.insert(e, og.GroundCover, { data: info.data, ...common }));
    return e;
  };
  const blades = (name: string, where: object, form: object) => must(world.insert(cover(name, where), og.CoverBlades, form));
  const model = (name: string, asset: string, density: number, where: object) => must(world.insert(cover(name, where), og.CoverModel, { model: must(og.load.gltf(world, asset)), density }));
  /** A field of photographed plants, four to a sheet, each `height` tall at most and `wide` for its height. */
  const cards = (sheet: string, height: number, wide: number, form: object) => ({
    texture: must(og.load.texture(world, `base/flora/${sheet}`)), variants: 4, crossed: true, height, width: height * wide, heightVariation: 0.45, lean: 0.12, curve: 0.12, clumpLean: 0.1, dryness: 0,
    baseColor: { r: 0.62, g: 0.62, b: 0.62 }, tipColor: { r: 0.85, g: 0.85, b: 0.85 }, ...form,
  });
  // Eight covers colour the ground past where they are drawn: the first eight here.
  // The flats: snow tussock, waist high, each a fountain of straw that has greened towards its foot, with gravel and turf
  // open between them, tall in the swales, low on the rises and where cars have pressed it by the road; the red kind in the damper stretches. Browntop gone to seed, daisies, hawkweed and dock in the turf.
  const open = { layers: bit(TUSSOCK), densityMap: grows, waterDepthMax: 0 }, stands = must(og.load.texture(world, "base/ground/stands"));
  const tuft = { heightMap: stands, heightVariation: 0.55, width: 0.0065, tufts: 0.8, clumpLean: 0.95, curve: 1, lean: 0.2, translucency: 0.75, stiffness: 0.25 };
  const beside = { roadMin: 0.1, roadFade: 1.4 };
  blades("tussock", { ...open, ...beside, seed: 2, patchSize: 13, patchThreshold: 0.38 }, { ...tuft, density: 620, height: 1.4, clumpSize: 1.45, dryness: 0.55, baseColor: { r: 0.12, g: 0.135, b: 0.04 }, tipColor: { r: 0.54, g: 0.47, b: 0.2 }, dryColor: { r: 0.68, g: 0.57, b: 0.29 } });
  blades("red-tussock", { ...open, ...beside, seed: 6, patchSize: 34, patchThreshold: 0.6 }, { ...tuft, density: 560, height: 1.55, clumpSize: 1.7, dryness: 0.3, baseColor: { r: 0.12, g: 0.085, b: 0.03 }, tipColor: { r: 0.42, g: 0.27, b: 0.11 }, dryColor: { r: 0.5, g: 0.35, b: 0.16 } });
  blades("turf", { ...open, seed: 4, patchSize: 5, patchThreshold: 0.16 }, { density: 900, height: 0.13, heightVariation: 0.75, width: 0.005, curve: 0.8, dryness: 0.6, tufts: 0.25, baseColor: { r: 0.045, g: 0.058, b: 0.018 }, tipColor: { r: 0.19, g: 0.21, b: 0.065 }, dryColor: { r: 0.42, g: 0.34, b: 0.16 } });
  // Where the wheels seldom come the turf has crept in over the thrown stone, in tufts with gravel between.
  const verge = { layers: bit(TUSSOCK, SCREE, LOOSE), densityMap: grows, waterDepthMax: 0, roadMin: -1.7, roadMax: 1.6, roadFade: 0.9 };
  const creeping = { ...tuft, heightMap: 0, heightVariation: 0.75, width: 0.005, dryness: 0.6, baseColor: { r: 0.075, g: 0.085, b: 0.028 }, tipColor: { r: 0.4, g: 0.36, b: 0.15 }, dryColor: { r: 0.6, g: 0.5, b: 0.26 } };
  blades("verge-tufts", { ...verge, seed: 61, patchSize: 2.6, patchThreshold: 0.44 }, { ...creeping, density: 900, height: 0.42, clumpSize: 0.5 });
  // Between the wheels a few low ones hold on, where the car's floor clips them.
  blades("crown-tufts", { layers: bit(LOOSE), waterDepthMax: 0, roadMax: -2.6, roadFade: 0.3, seed: 69, patchSize: 1.7, patchThreshold: 0.6 }, { ...creeping, density: 520, height: 0.16, clumpSize: 0.3 });
  blades("seedgrass", { ...open, densityMap: stands, seed: 8, patchSize: 9, patchThreshold: 0.46 }, cards("seedgrass", 0.85, 0.5, { density: 12, heightVariation: 0.5 }));
  // Between them old tussocks dead and grey, and stands the snow of last winter has laid flat.
  blades("dead-tussock", { ...open, ...beside, seed: 51, patchSize: 7, patchThreshold: 0.6 }, { ...tuft, density: 300, height: 0.95, clumpSize: 1.2, lean: 0.45, dryness: 0.9, baseColor: { r: 0.15, g: 0.125, b: 0.075 }, tipColor: { r: 0.5, g: 0.45, b: 0.33 }, dryColor: { r: 0.62, g: 0.57, b: 0.45 } });
  blades("laid-tussock", { ...open, seed: 53, patchSize: 9, patchThreshold: 0.58 }, { ...tuft, heightMap: 0, density: 420, height: 0.8, clumpSize: 1.6, tufts: 0.5, clumpLean: 0.3, lean: 1, dryness: 0.8, baseColor: { r: 0.2, g: 0.16, b: 0.07 }, tipColor: { r: 0.55, g: 0.47, b: 0.24 }, dryColor: { r: 0.66, g: 0.56, b: 0.32 } });
  // Under the beeches: moss over the litter, a thin shade grass where light falls, fern in the damp.
  const shade = { layers: bit(WOOD), densityMap: grows, waterDepthMax: 0 };
  blades("moss", { ...shade, seed: 13, patchSize: 5, patchThreshold: 0.36 }, { density: 1800, height: 0.024, heightVariation: 0.7, width: 0.01, tufts: 0.3, clumpSize: 0.3, dryness: 0, stiffness: 1, sway: 0, baseColor: { r: 0.025, g: 0.036, b: 0.006 }, tipColor: { r: 0.06, g: 0.085, b: 0.014 } });
  blades("wood-grass", { ...shade, seed: 5, patchSize: 5, patchThreshold: 0.5 }, { density: 130, height: 0.3, heightVariation: 0.8, width: 0.007, curve: 0.85, dryness: 0.25, tufts: 0.5, baseColor: { r: 0.015, g: 0.028, b: 0.007 }, tipColor: { r: 0.08, g: 0.125, b: 0.03 } });
  const fern = { ...shade, patchSize: 9, patchThreshold: 0.56, minScale: 0.6, maxScale: 1.7, align: 0.5, tilt: 8, colorVariation: 0.3, hueVariation: 0.15 };
  model("fern-a", "base/nature/fern-a", 0.8, { ...fern, seed: 7 });
  model("fern-b", "base/nature/fern-b", 0.8, { ...fern, seed: 8 });

  const herb = must(og.load.imagePixels(world, "plants/herbs", must(og.procgen.herbCards({ seed: 3, variants: 6, leaves: 18, leafLength: 0.5, leafWidth: 0.6, droop: 0.6 }))));
  blades("wood-herbs", { ...shade, seed: 11, patchSize: 6, patchThreshold: 0.56 }, { texture: herb.texture, variants: 6, crossed: true, density: 26, height: 0.2, heightVariation: 0.6, width: 0.2, lean: 0.2, curve: 0.3, baseColor: { r: 0.03, g: 0.055, b: 0.015 }, tipColor: { r: 0.075, g: 0.13, b: 0.03 } });
  model("fallen-branches", "base/models/fallen-branch", 0.34, { ...shade, seed: 17, patchSize: 6, patchThreshold: 0.35, minScale: 0.35, maxScale: 1.5, scaleSkew: 0.8, align: 1, tilt: 4 });
  blades("meadow-herbs", { ...open, seed: 9, patchSize: 6, patchThreshold: 0.5 }, cards("herbs", 0.26, 0.67, { density: 6 }));
  // Lupins stand in the cobbles by the stream and the lake, where the floods have cleared the grass.
  blades("lupins", { layers: bit(COBBLE), densityMap: grows, waterDepthMax: -0.15, seed: 12, patchSize: 13, patchThreshold: 0.64 }, cards("lupin", 0.95, 0.5, { density: 3, heightVariation: 0.5 }));
  blades("lupins-out", { ...open, seed: 14, patchSize: 24, patchThreshold: 0.7 }, cards("lupin", 0.9, 0.5, { density: 1.8, heightVariation: 0.5 }));

  // What stands taller than the snow is deep: bleached tussock.
  const snowed = { layers: bit(FIRN, THAW), densityMap: grows, waterDepthMax: 0 };
  blades("snow-tussock", { ...snowed, seed: 31, patchSize: 11, patchThreshold: 0.67 }, { ...tuft, heightMap: 0, density: 70, height: 0.75, heightVariation: 0.9, width: 0.016, clumpSize: 1.3, tufts: 0.8, lean: 0.75, dryness: 0.9, baseColor: { r: 0.2, g: 0.15, b: 0.07 }, tipColor: { r: 0.46, g: 0.38, b: 0.21 }, dryColor: { r: 0.56, g: 0.47, b: 0.29 } });

  const geometry = must(og.render.rockGeometry(world, { seed: 21 }));
  const material = must(og.render.standardMaterial(world, { color: { r: 0.24, g: 0.235, b: 0.225 }, roughness: 0.9 }));
  const cobbles = cover("cobbles", { layers: bit(COBBLE, SCREE), seed: 21, minScale: 0.05, maxScale: 0.4, scaleSkew: 1.6, scaleJitter: 0.3, tilt: 25, align: 0.7, sink: 0.22 });
  must(world.insert(cobbles, og.CoverMesh, { geometry, material, density: 3.4 }));
  // Stones the wheels have thrown lie where the ground is loose, none in the packed lines.
  const pebble = must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.285, b: 0.26 }, roughness: 0.92 }));
  const stones = cover("stones", { layers: bit(TRACK, LOOSE), seed: 23, minScale: 0.012, maxScale: 0.08, scaleSkew: 1.7, scaleJitter: 0.3, tilt: 40, align: 0.5, sink: 0.2, colorVariation: 0.45 });
  must(world.insert(stones, og.CoverMesh, { geometry, material: pebble, density: 20 }));
  // Outside the wheels' lines it lies as they threw it: chips in loose bands, and along the shoulder fists of it in heaps.
  const thrown = { layers: bit(TRACK, LOOSE, SCREE), scaleJitter: 0.4, tilt: 60, align: 0.5, sink: 0.25, colorVariation: 0.45 };
  must(world.insert(cover("chips", { ...thrown, roadMin: -2.8, roadMax: 0, roadFade: 0.5, seed: 65, patchSize: 2.2, patchThreshold: 0.42, minScale: 0.01, maxScale: 0.045, scaleSkew: 1 }), og.CoverMesh, { geometry, material: pebble, density: 70 }));
  must(world.insert(cover("heaped-stone", { ...thrown, roadMin: -1.6, roadMax: 0.1, roadFade: 0.4, seed: 67, patchSize: 3, patchThreshold: 0.42, minScale: 0.025, maxScale: 0.12, scaleSkew: 1.6 }), og.CoverMesh, { geometry, material: pebble, density: 34 }));
  // Under the trees nobody has rolled the broken stone in: it lies loose, most in the bank along the side.
  const broken = cover("broken-stone", { layers: bit(SHINGLE, LOOSE), seed: 45, patchSize: 3, patchThreshold: 0.35, minScale: 0.02, maxScale: 0.16, scaleSkew: 1.9, scaleJitter: 0.35, tilt: 40, align: 0.5, sink: 0.2, colorVariation: 0.45 });
  must(world.insert(broken, og.CoverMesh, { geometry, material: must(og.render.standardMaterial(world, { color: { r: 0.135, g: 0.122, b: 0.1 }, roughness: 0.95 })), density: 8 }));
  // Grass on the strip the wheels leave between them, and the leaves the trees have shed over the road.
  blades("crown-grass", { layers: bit(CROWN), seed: 41, patchSize: 4, patchThreshold: 0.1, waterDepthMax: 0 }, { density: 1900, height: 0.24, heightVariation: 0.8, width: 0.007, curve: 0.8, lean: 0.35, tufts: 0.6, clumpSize: 0.3, dryness: 0.4, baseColor: { r: 0.03, g: 0.045, b: 0.014 }, tipColor: { r: 0.13, g: 0.17, b: 0.05 }, dryColor: { r: 0.36, g: 0.29, b: 0.14 } });
  const shed = cover("leaves", { layers: bit(SHINGLE, CROWN, WOOD), roadMin: -2.2, roadMax: 1.5, roadFade: 1.4, seed: 43, patchSize: 2.5, patchThreshold: 0.45, minScale: 0.7, maxScale: 1.4, align: 1, colorVariation: 0.5, hueVariation: 0.3 });
  must(world.insert(shed, og.CoverMesh, { geometry: leaves(world), material: must(og.render.standardMaterial(world, { color: { r: 0.36, g: 0.19, b: 0.065 }, roughness: 0.8, side: "double" })), density: 5 }));
  // Lumps the plough and the wheels have broken off the banks, and the few stones the wind keeps bare of snow.
  const packed = must(og.render.standardMaterial(world, { color: { r: 0.74, g: 0.82, b: 0.9 }, roughness: 0.85 }));
  const lumps = cover("snow-lumps", { layers: bit(HEAP), seed: 33, patchSize: 5, patchThreshold: 0.5, minScale: 0.03, maxScale: 0.42, scaleSkew: 2, scaleJitter: 0.35, tilt: 40, align: 0.5, sink: 0.2, colorVariation: 0.08 });
  must(world.insert(lumps, og.CoverMesh, { geometry, material: packed, density: 5 }));
  const bare = cover("snow-stones", { layers: bit(FIRN, THAW, HEAP), seed: 35, patchSize: 14, patchThreshold: 0.68, minScale: 0.05, maxScale: 0.36, scaleSkew: 1.6, scaleJitter: 0.35, tilt: 45, align: 0.5, sink: 0.15, colorVariation: 0.3 });
  must(world.insert(bare, og.CoverMesh, { geometry, material: must(og.render.standardMaterial(world, { color: { r: 0.12, g: 0.12, b: 0.115 }, roughness: 0.9, snow: 0.45 })), density: 0.5 }));
  return ground;
}

/** A handful of fallen leaves over half a metre, each creased along its middle and lying a little askew. */
function leaves(world: World): Geometry {
  const positions: number[] = [], indices: number[] = [], roll = (k: number, i: number) => must(og.procgen.noise({ seed: 50 + k, frequency: 0.73 }, i * 1.37, k, 0));
  for (let i = 0; i < 26; i++) {
    const turn = 9 * roll(0, i), x = 0.55 * roll(1, i), z = 0.55 * roll(2, i), long = 0.026 + 0.012 * roll(3, i), wide = long * 0.62, c = Math.cos(turn), s = Math.sin(turn), k = positions.length / 3;
    const left = 0.011 + 0.006 * roll(4, i), right = 0.01 + 0.006 * roll(5, i);
    for (const [u, v, y] of [[-long, 0, 0.004], [-long * 0.45, wide * 0.85, left], [long * 0.35, wide * 0.8, left], [long, 0, 0.006], [long * 0.35, -wide * 0.8, right], [-long * 0.45, -wide * 0.85, right]] as const) positions.push(x + c * u - s * v, y, z + s * u + c * v);
    indices.push(k, k + 1, k + 2, k, k + 2, k + 3, k, k + 3, k + 4, k, k + 4, k + 5);
  }
  return must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), indices: new Uint32Array(indices), physics: false }));
}

/** The cars before this one: where each stretch of road is soft, how many have been through it, and how far they strayed (m). */
const BEFORE = [{ along: STAGE.along.mud, cars: 3, stray: 0.16 }, { along: STAGE.along.slush, cars: 4, stray: 0.2 }];
/** Half a car's track, the width of its tyre, and what each bears. */
const HALF_TRACK = 0.845, TYRE = 0.24, LOAD = 3500;

/** Once the road is known: the ruts of the cars that ran before this one. */
export function startTracks(world: World, ground: Entity): void {
  for (const { along: [from, to], cars, stray } of BEFORE) for (let car = 0; car < cars; car++) for (const side of [-HALF_TRACK, HALF_TRACK]) {
    const points = [];
    for (let d = from! - 20; d < Math.min(to! + 10, course(world).whole); d += 2) {
      const p = pointAt(world, d), h = headingAt(world, d), off = side + stray * 2 * must(og.procgen.noise({ seed: 31 + car, frequency: 1 / 23 }, d, 0, 0));
      points.push({ x: p.x - Math.cos(h) * off, y: p.y, z: p.z + Math.sin(h) * off });
    }
    must(og.physics.layTrack(world, ground, { points, width: TYRE, load: LOAD }));
  }
}
