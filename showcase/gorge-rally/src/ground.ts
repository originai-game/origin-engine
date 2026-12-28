// The valley's floor and what grows and lies low on it, the mountains round it,
// and its waters. The trees and boulders are the scene's scatter.
import { og, quat, type Entity, type World } from "@origingame/engine";
import { MOUNTAINS } from "../lib/route.ts";
import { STAGE } from "../lib/stage.ts";
import { headingAt, pointAt } from "./course.ts";
import { must } from "./must.ts";
import { startWaters } from "./waters.ts";

/** What the ground is made of (TerrainLayerDesc.surfaceTag). */
export const Surface = { Grass: 1, Rock: 2, Gravel: 3, Track: 4, Mud: 5, Snow: 6, Slush: 7 } as const;
const bit = (...layers: number[]) => layers.reduce((mask, l) => mask | (1 << l), 0);
const TUSSOCK = 0, COBBLE = 2, TRACK = 3, WOOD = 4, SCREE = 5, LOOSE = 8, FIRN = 9, THAW = 10;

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
  // The flats: gold tussock and patches of the red, browntop gone to seed between them and turf
  // under them, all short or few beside the road; daisies, hawkweed and dock in the turf.
  const open = { layers: bit(TUSSOCK), densityMap: grows, waterDepthMax: 0 }, stands = must(og.load.texture(world, "base/ground/stands"));
  const tuft = { heightMap: stands, heightVariation: 0.75, width: 0.007, tufts: 0.7, clumpLean: 0.95, curve: 0.95, lean: 0.4, translucency: 0.75 };
  blades("tussock", { ...open, seed: 2, patchSize: 11, patchThreshold: 0.26 }, { ...tuft, density: 520, height: 0.82, clumpSize: 0.8, dryness: 0.6, baseColor: { r: 0.16, g: 0.125, b: 0.045 }, tipColor: { r: 0.5, g: 0.4, b: 0.17 }, dryColor: { r: 0.62, g: 0.49, b: 0.24 } });
  blades("red-tussock", { ...open, seed: 6, patchSize: 34, patchThreshold: 0.56 }, { ...tuft, density: 520, height: 1.05, clumpSize: 1.1, dryness: 0.3, baseColor: { r: 0.12, g: 0.07, b: 0.028 }, tipColor: { r: 0.42, g: 0.23, b: 0.09 }, dryColor: { r: 0.5, g: 0.33, b: 0.15 } });
  blades("turf", { ...open, seed: 4, patchSize: 5, patchThreshold: 0.16 }, { density: 900, height: 0.13, heightVariation: 0.75, width: 0.005, curve: 0.8, dryness: 0.6, tufts: 0.25, baseColor: { r: 0.045, g: 0.058, b: 0.018 }, tipColor: { r: 0.19, g: 0.21, b: 0.065 }, dryColor: { r: 0.42, g: 0.34, b: 0.16 } });
  blades("seedgrass", { ...open, densityMap: stands, seed: 8, patchSize: 9, patchThreshold: 0.46 }, cards("seedgrass", 0.85, 0.5, { density: 12, heightVariation: 0.5 }));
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

  // What stands taller than the snow is deep: bleached tussock in the lee of a stone, and the stones.
  const snowed = { layers: bit(FIRN, THAW), densityMap: grows, waterDepthMax: 0 };
  const bleached = { ...tuft, heightMap: 0, heightVariation: 0.9, tufts: 0.6, lean: 0.75, dryness: 0.9, baseColor: { r: 0.2, g: 0.15, b: 0.07 }, tipColor: { r: 0.46, g: 0.38, b: 0.21 }, dryColor: { r: 0.56, g: 0.47, b: 0.29 } };
  blades("snow-tussock", { ...snowed, seed: 31, patchSize: 11, patchThreshold: 0.6 }, { ...bleached, density: 260, height: 0.75, clumpSize: 1.3 });
  blades("snow-grass", { ...snowed, seed: 37, patchSize: 4, patchThreshold: 0.62 }, { ...bleached, density: 150, height: 0.3, clumpSize: 0.45, tufts: 0.4 });

  const geometry = must(og.render.rockGeometry(world, { seed: 21 }));
  const material = must(og.render.standardMaterial(world, { color: { r: 0.24, g: 0.235, b: 0.225 }, roughness: 0.9 }));
  const cobbles = cover("cobbles", { layers: bit(COBBLE, SCREE), seed: 21, minScale: 0.05, maxScale: 0.4, scaleSkew: 1.6, scaleJitter: 0.3, tilt: 25, align: 0.7, sink: 0.22 });
  must(world.insert(cobbles, og.CoverMesh, { geometry, material, density: 3.4 }));
  must(world.insert(cover("snow-stones", { ...snowed, seed: 33, patchSize: 9, patchThreshold: 0.55, minScale: 0.08, maxScale: 0.75, scaleSkew: 2, scaleJitter: 0.35, tilt: 25, align: 0.6, sink: 0.3 }), og.CoverMesh, { geometry, material, density: 0.55 }));
  // Stones the wheels have thrown lie where the ground is loose, none in the packed lines.
  const pebble = must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.285, b: 0.26 }, roughness: 0.92 }));
  const stones = cover("stones", { layers: bit(TRACK, LOOSE), seed: 23, minScale: 0.012, maxScale: 0.065, scaleSkew: 1.7, scaleJitter: 0.3, tilt: 40, align: 0.5, sink: 0.2, colorVariation: 0.45 });
  must(world.insert(stones, og.CoverMesh, { geometry, material: pebble, density: 20 }));
  return ground;
}

/** The two lines the cars before this one have worn, either side of the road's middle, and how wide they are. */
const RUTS = [-0.875, 0.875], RUT = 0.62;

/** Once the road is known: the mud those cars squeezed out of their ruts, in broken, slumped banks along both sides of each. */
export function startRutBanks(world: World): void {
  const data = must(og.terrain.load(world, "base/terrain/valley")).data;
  const [from, to] = [STAGE.along.mud[0]! + 2, STAGE.along.mud[1]! - 2], middle = pointAt(world, (from + to) / 2), STEP = 0.14, ACROSS = 10;
  const positions: number[] = [], uvs: number[] = [], indices: number[] = [];
  const at = (x: number, z: number, wave: number) => must(og.procgen.noise({ seed: 19, frequency: 1 / wave }, x, 0, z));
  for (const rut of RUTS) for (const side of [-1, 1]) {
    const first = positions.length / 3, rows = Math.floor((to - from) / STEP);
    for (let r = 0; r <= rows; r++) {
      const d = from + r * STEP, p = pointAt(world, d), h = headingAt(world, d), cos = Math.cos(h), sin = Math.sin(h);
      const swell = Math.max(0, 0.3 + 1.3 * at(p.x + rut * 31, p.z + side * 17, 2.6)) * Math.min(1, (d - from) / 5, (to - d) / 5);
      const wander = 0.09 * at(p.x + side * 9, p.z + rut * 13, 1.7), wide = 0.3 + 0.22 * swell;
      for (let a = 0; a <= ACROSS; a++) {
        // Steep towards the wheel that pushed it up, falling away outside.
        const t = a / ACROSS, off = rut + wander + side * (RUT / 2 + t * wide), x = p.x - cos * off, z = p.z + sin * off;
        const lump = 0.75 + 0.5 * at(x, z, 0.3), rise = 0.1 * swell * lump * Math.sin(Math.PI * t ** 0.7) ** 2;
        positions.push(x - middle.x, must(og.terrain.sample(world, { data, x, z })).height + rise - 0.02 - middle.y, z - middle.z);
        uvs.push(x / 1.3, z / 1.3);
        if (r < rows && a < ACROSS) {
          const k = first + r * (ACROSS + 1) + a, l = k + ACROSS + 1;
          indices.push(...(side > 0 ? [k, k + 1, l, k + 1, l + 1, l] : [k, l, k + 1, k + 1, l, l + 1]));
        }
      }
    }
  }
  const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), uvs: new Float32Array(uvs), indices: new Uint32Array(indices), physics: false }));
  const material = must(og.render.standardMaterial(world, { map: must(og.load.texture(world, "base/ground/mud")), normalMap: must(og.load.texture(world, "base/ground/mud-normal")), color: { r: 0.8, g: 0.78, b: 0.76 }, roughness: 0.42 }));
  const banks = must(world.spawn({ name: "rut-banks", position: middle }));
  must(world.insert(banks, og.Mesh, { geometry, material, castShadow: true }));
}

/** The two lines the wheels have cut down to the earth where the road runs through snow, torn along their edges. */
export function startSlushRuts(world: World): void {
  const data = must(og.terrain.load(world, "base/terrain/valley")).data, texture = must(og.load.texture(world, "base/ground/slush-rut")), normalMap = must(og.load.texture(world, "base/ground/slush-rut-normal"));
  // The strip is twice as long as a piece, so that pieces follow the bends.
  const from = STAGE.along.slush[0]! - 14, to = STAGE.along.slush[1]! - 10, LONG = 1.96, WIDE = 0.98, down = quat.fromEuler({ x: -Math.PI / 2, y: 0, z: 0 });
  for (const rut of RUTS) {
    const place = (d: number) => {
      const p = pointAt(world, d), h = headingAt(world, d), off = rut + 0.16 * must(og.procgen.noise({ seed: 31, frequency: 1 / 9 }, d, rut * 7, 0));
      return { x: p.x - Math.cos(h) * off, z: p.z + Math.sin(h) * off };
    };
    for (let i = 0, d = from; d < to; i++, d += LONG) {
      const a = place(d), b = place(d + LONG), x = (a.x + b.x) / 2, z = (a.z + b.z) / 2, half = (i + (rut > 0 ? 1 : 0)) % 2;
      const along = quat.fromEuler({ x: 0, y: Math.atan2(b.x - a.x, b.z - a.z) + Math.PI, z: 0 });
      const piece = must(world.spawn({ name: `slush-rut/${rut > 0 ? "left" : "right"}/${i}`, position: { x, y: must(og.terrain.sample(world, { data, x, z })).height, z }, quaternion: quat.multiply(along, down), scale: { x: WIDE, y: LONG + 0.01, z: 0.5 } }));
      must(world.insert(piece, og.Decal, { texture, normalMap, uvMin: { x: 0, y: half ? 0 : 0.5 }, uvMax: { x: 1, y: half ? 0.5 : 1 }, roughness: 0.4 }));
    }
  }
}
