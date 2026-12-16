import { defineResource, defineSystem, InstanceSet, og, u32, type Entity, type PlaceExclusion, type TerrainData, type Vector3, type World } from "@origingame/engine";
import { GROTTO_BLOWHOLE, GROTTO_MOUTH, ISLAND_SIZE } from "../lib/landmarks.ts";
import { groundAt, Island, islandTerrain, type Settlement } from "./island.ts";
import { SHRINES } from "./relics.ts";
import { Wayshrine } from "./schema/shrines.ts";
import { Shrine } from "./shrines.ts";
import { Meadow } from "./wisps.ts";

/** The kinds of the island's placed copies: the grove's trees are placed as pines, and each is then one of its trees. */
const PINE = 1;
const BOULDER = 2;
const PINE_TALL = 3;
const OAK = 4;
/** The bytes of one placed copy (og.procgen.place's layout): position f32 x3, then turn, scale, kind and tags. */
const STRIDE = 32;
/** Where a copy's kind lies in it (a u16). */
const KIND_AT = 26;
/** Metres between the ground samples the grove is placed over. */
const GROVE_SPACING = 4;
/** The terrain layer the roads stage paves (lib/grotto.ts); layers from it up are no ground for the grove. */
const ROAD_LAYER = 2;
/** How far from a kindled wayshrine the grove falls back. */
const GLADE = 12;

/** The island's grass and flowers, its grove of pines and boulders in one instance set, and its landmarks. */
export function startScenery(world: World): void {
  const island = islandTerrain(world);
  if (island === null) return;
  const grass = world.spawn({ name: "island/grass" });
  if (grass.ok) {
    world.insert(grass.value, og.GroundCover, { data: island.data, layers: 1, colorVariation: 0.48 });
    // Loose tussocks with cool roots and patches of pale straw.
    world.insert(grass.value, og.CoverBlades, {
      height: 0.54,
      width: 0.024,
      heightVariation: 0.84,
      curve: 0.6,
      clumpSize: 1.25,
      tufts: 0.06,
      dryness: 0.4,
      sway: 0.6,
      baseColor: { r: 0.018, g: 0.055, b: 0.027 },
      tipColor: { r: 0.14, g: 0.29, b: 0.125 },
      dryColor: { r: 0.43, g: 0.34, b: 0.19 },
      roughness: 0.78,
    });
  }

  plantGrove(world);
  growUnderstory(world, island.data);

  const scree = og.load.scene(world, "base/scatter/scree");
  if (!scree.ok) throw new Error(scree.reason);
  world.instantiate(scree.value, { name: "island/scree" });

  const ruin = og.load.gltf(world, "base/models/ruin");
  if (ruin.ok) {
    const x = GROTTO_MOUTH.x;
    const z = GROTTO_MOUTH.z - 12;
    world.instantiate(ruin.value, {
      name: "coastal-ruin",
      position: { x, y: groundAt(world, x, z) - 0.85, z },
      quaternion: og.transform.fromHeading(0.15),
    });
  }
  // Grounded surf boulders nestled along the waterline outside the grotto mouth and sea arch footings (clear of the tunnel).
  const mouthBoulder = og.load.gltf(world, "base/models/boulder");
  if (mouthBoulder.ok) {
    const rocks: ReadonlyArray<{ x: number; z: number; yOff: number; scale: number; yaw: number }> = [
      { x: -24.0, z: 132.0, yOff: -0.25, scale: 2.1, yaw: 0.4 },
      { x: -26.0, z: 133.0, yOff: 0.35, scale: 1.9, yaw: 1.8 },
      { x: -38.0, z: 133.0, yOff: 0.35, scale: 2.0, yaw: 2.5 },
      { x: -40.0, z: 131.0, yOff: -0.25, scale: 2.1, yaw: 0.9 },
      { x: -43.2, z: 126.2, yOff: -0.55, scale: 2.1, yaw: 3.7 },
      { x: -56.4, z: 126.4, yOff: 0.2, scale: 2.3, yaw: 5.1 },
    ];
    for (const [i, r] of rocks.entries()) {
      world.instantiate(mouthBoulder.value, {
        name: `coastal-grotto/rock-${i}`,
        position: { x: r.x, y: groundAt(world, r.x, r.z) + r.yOff, z: r.z },
        quaternion: og.transform.fromHeading(r.yaw),
        scale: { x: r.scale, y: r.scale * 1.15, z: r.scale },
      });
    }
  }
}

/** The keeper's plot, the settlement's last (the village stands a house on each): its middle at its height and the middle of its front edge, on the road. */
export function cottagePlot({ plots }: Settlement): { middle: Vector3; front: Vector3 } | null {
  const plot = plots[plots.length - 1];
  if (plot === undefined) return null;
  const [a, b, c, d] = plot.corners;
  const middle = { x: (a!.x + b!.x + c!.x + d!.x) / 4, y: plot.height, z: (a!.y + b!.y + c!.y + d!.y) / 4 };
  return { middle, front: { x: (a!.x + b!.x) / 2, y: plot.height, z: (a!.y + b!.y) / 2 } };
}

/** The grove's instance set, drawn and collided per kind by the children of island/grove. */
function plantGrove(world: World): void {
  const placed = placeGrove(world);
  const set = og.terrain.createInstances(world, placed);
  if (!set.ok) throw new Error(set.reason);
  const state = world.resource(Grove);
  if (state.ok) Object.assign(state.value, { set: set.value, copies: placed.byteLength / STRIDE, glades: 0 });
  // Placed copies stand in metres from the lattice's first sample, the island's -x, -z corner.
  const corner = -ISLAND_SIZE / 2;
  const grove = world.spawn({ name: "island/grove", position: { x: corner, y: 0, z: corner } });
  if (!grove.ok) return;
  // The three offline-grown models share the same instance set and wind field.
  const kinds = [
    { kind: PINE, name: "pines", model: og.load.gltf(world, "base/models/island-pine-a"), sway: 1 },
    { kind: PINE_TALL, name: "tall-pines", model: og.load.gltf(world, "base/models/island-pine-b"), sway: 1 },
    { kind: OAK, name: "oaks", model: og.load.gltf(world, "base/models/island-oak"), sway: 1 },
    { kind: BOULDER, name: "boulders", model: og.load.gltf(world, "base/models/boulder"), sway: 0 },
  ] as const;
  for (const k of kinds) {
    const of = world.spawn({ name: `island/grove/${k.name}`, parent: grove.value });
    if (!of.ok || !k.model.ok) continue;
    world.insert(of.value, og.GroundCover, { instances: set.value, kind: k.kind, hueVariation: k.kind === BOULDER ? 0 : 0.18, seasonal: k.kind === OAK });
    world.insert(of.value, og.CoverModel, { model: k.model.value, sway: k.sway });
    const copies = { instances: set.value, instanceKind: k.kind, layers: 1 };
    if (k.kind === BOULDER) {
      world.insert(of.value, og.Collider, { ...copies, shape: "sphere", radius: 0.9, offset: { x: 0, y: 0.4, z: 0 } });
    } else {
      const info = og.load.gltfInfo(world, k.model.value);
      if (!info.ok) throw new Error(info.reason);
      world.insert(of.value, og.Collider, { ...copies, shape: "capsules", mesh: info.value.parts[0]!.geometry });
    }
  }
  carveGrove(world);
}

function carveGrove(world: World): void {
  const meadow = world.resource(Meadow);
  if (!meadow.ok || !meadow.value.nav) return;
  const result = og.nav.carveColliders(world, meadow.value.nav, 0, 65536, groveHolders(world));
  if (!result.ok) throw new Error(result.reason);
  meadow.value.polygons = result.value.polygons;
}

/**
 * Pines in clusters and boulders among them over the ground as it stands now, kept off the shore, the roads'
 * plots, the wayshrines (wider round a kindled one), their caches and the sprint lane to the hearth.
 */
function placeGrove(world: World): Uint8Array {
  const samples = ISLAND_SIZE / GROVE_SPACING + 1;
  const half = (samples - 1) / 2;
  const island = islandTerrain(world);
  if (!island) throw new Error("The grove needs the island terrain");
  const grid = og.terrain.sampleGrid(world, {
    first: { data: island.data, x: -ISLAND_SIZE / 2, z: -ISLAND_SIZE / 2 },
    columns: samples, rows: samples, spacing: { x: GROVE_SPACING, y: GROVE_SPACING },
  });
  if (!grid.ok) throw new Error(grid.reason);
  const { heights, slopes, layers, solid } = grid.value;
  // One field: 1 where the ground is wild (its grass or rock layer), 0 on the roads' and plots' paving.
  const wild = new Float32Array(samples * samples);
  for (let i = 0; i < heights.length; i++) {
    // Above the bench, flat samples can be the narrow lips of bare scarps.
    wild[i] = solid[i] && layers[i]! < ROAD_LAYER && slopes[i]! < 26 && (heights[i]! < 23 || layers[i] === 0) ? 1 : 0;
  }
  const clear: PlaceExclusion[] = [
    { kind: "polygon", points: [{ x: -8, y: -60 }, { x: 8, y: -60 }, { x: 8, y: -20 }, { x: -8, y: -20 }] },
    { kind: "circle", points: [{ x: GROTTO_MOUTH.x, y: GROTTO_MOUTH.z }], size: 9 },
    // The blowhole opens in a glade: no pine stands over the shaft or between it and its view.
    { kind: "circle", points: [{ x: GROTTO_BLOWHOLE.x, y: GROTTO_BLOWHOLE.z }], size: 14 },
  ];
  // The grove's four-metre lattice misses narrow verges. Reserve the actual
  // swept road plus three metres on either side for overhanging branches.
  const roads = og.terrain.roads(world, island.data);
  if (roads.ok) {
    for (const road of roads.value) {
      clear.push({ kind: "path", size: road.width + 6, points: road.stations.map(({ position }) => ({ x: position.x, y: position.z })) });
    }
  }
  const rows = og.table.rows(world, SHRINES);
  for (const [i, row] of (rows.ok ? rows.value : []).entries()) {
    const shrine = og.table.get(world, row, Wayshrine);
    const entity = world.find(`shrine-${i}`);
    const state = entity === null ? null : world.get(entity, Shrine);
    const kindled = state?.ok === true && state.value.kindled;
    if (!shrine.ok) continue;
    clear.push({ kind: "circle", points: [{ x: shrine.value.x, y: shrine.value.z }], size: kindled ? GLADE : 7 });
    clear.push({ kind: "circle", points: [{ x: shrine.value.cacheX, y: shrine.value.cacheZ }], size: 4 });
  }
  const placed = og.procgen.place({
    spacingX: GROVE_SPACING,
    spacingZ: GROVE_SPACING,
    startX: -half,
    startZ: -half,
    columns: samples,
    rows: samples,
    heights,
    fields: wild,
    layers: [
      { kind: PINE, seed: 21, radius: 8, rounds: 6, density: [{ field: 0, min: 0.5, max: 1.5 }], priority: 1, footprint: 1.5, clusterScale: 30, clusterThreshold: 0.45, minScale: 0.5, maxScale: 0.9, scaleSkew: 0.6, tilt: 4, exclude: clear },
      { kind: BOULDER, seed: 22, radius: 14, rounds: 4, density: [{ field: 0, min: 0.5, max: 1.5 }], footprint: 1, minScale: 0.9, maxScale: 1.9, scaleJitter: 0.3, align: 0.7, sink: 0.25, exclude: clear },
    ],
  });
  if (!placed.ok) throw new Error(placed.reason);
  return aboveShore(placed.value.instances);
}

/**
 * The copies standing on dry ground: nothing of the grove grows on the beach or in the sea. Each tree placed is a
 * pine, a tall pine or an oak by where it stands (about 9 in 20, 7 in 20 and 4 in 20), the same on every run.
 */
function aboveShore(instances: Uint8Array): Uint8Array {
  const view = new DataView(instances.buffer, instances.byteOffset, instances.byteLength);
  const out = new Uint8Array(instances.byteLength);
  const kinds = new DataView(out.buffer);
  let n = 0;
  for (let at = 0; at < instances.byteLength; at += STRIDE) {
    if (view.getFloat32(at + 4, true) <= 3.4) continue;
    out.set(instances.subarray(at, at + STRIDE), n);
    if (view.getUint16(at + KIND_AT, true) === PINE) {
      const draw = (Math.imul(Math.round(view.getFloat32(at, true) * 8), 73856093) ^ Math.imul(Math.round(view.getFloat32(at + 8, true) * 8), 19349663)) >>> 0;
      const share = draw % 20;
      kinds.setUint16(n + KIND_AT, share < 9 ? PINE : share < 16 ? PINE_TALL : OAK, true);
    }
    n += STRIDE;
  }
  return out.slice(0, n);
}

/** Whole plants retain their stems, leaves and flowers. Tulips favour the dry banks, ferns the damp groves. */
function growUnderstory(world: World, data: TerrainData): void {
  const covers = [
    { name: "flowers", model: "base/models/island-daisy", density: 0.6, cover: { seed: 5, patchSize: 14, patchThreshold: 0.55, minScale: 0.85, maxScale: 1.5 } },
    { name: "tulips", model: "base/models/island-tulip", density: 1.2, cover: { seed: 19, patchSize: 6, patchThreshold: 0.62, moistureMax: 0.55, minScale: 1, maxScale: 1.65, hueVariation: 0.06 } },
    { name: "scrub", model: "base/models/island-shrub", density: 0.02, cover: { seed: 31, patchSize: 26, patchThreshold: 0.58, footprint: 1.2, minScale: 0.6, maxScale: 1.3, hueVariation: 0.15 } },
    { name: "ferns", model: "base/models/island-fern", density: 0.5, cover: { seed: 37, patchSize: 11, patchThreshold: 0.62, moistureMin: 0.6, minScale: 0.7, maxScale: 1.4, hueVariation: 0.1 } },
  ] as const;
  for (const c of covers) {
    const model = og.load.gltf(world, c.model);
    const of = world.spawn({ name: `island/${c.name}` });
    if (!model.ok || !of.ok) continue;
    world.insert(of.value, og.GroundCover, { data, layers: 1, ...c.cover });
    world.insert(of.value, og.CoverModel, { model: model.value, density: c.density, sway: 1 });
  }
}

/** The grove's instance set, how many copies it holds and which wayshrines' glades it was placed round (a bit each). */
export const Grove = defineResource("Grove", { set: InstanceSet(), copies: u32(0), glades: u32(0) });

/** A wayshrine kindled since the grove was placed opens a glade: the grove is placed again round it and its set updated. */
export const GroveGlades = defineSystem(
  "GroveGlades",
  { reads: [Shrine, Island, og.Terrain, og.Transform, og.Parent, og.Collider], writes: [Grove, Meadow, og.GroundCover, og.Collider] },
  (_q, _time, world) => {
    const grove = world.resource(Grove);
    if (!grove.ok || grove.value.set === 0) return;
    const glades = kindledShrines(world);
    if (glades === grove.value.glades) return;
    const placed = placeGrove(world);
    const updated = og.terrain.updateInstances(world, grove.value.set, placed);
    og.assert.always(updated.ok, "the grove's set takes the re-placed grove");
    if (updated.ok) carveGrove(world);
    const felled = grove.value.copies - placed.byteLength / STRIDE;
    grove.value.glades = glades;
    grove.value.copies = placed.byteLength / STRIDE;
    og.assert.reachable("a kindled wayshrine opens a glade in the grove", { felled });
  },
);

/**
 * A new journey, after its restore: the grove's records let go of the set the restored world names, `made` (the
 * set the ending journey drew) is freed, and the grove is made again in a new set round the wayshrines kindled now.
 */
export function remakeGrove(world: World, made: InstanceSet): void {
  const grove = world.resource(Grove);
  if (!grove.ok) return;
  const holders = groveHolders(world);
  for (const h of holders) {
    world.set(h, og.GroundCover, { instances: 0 as InstanceSet });
    world.set(h, og.Collider, { instances: 0 as InstanceSet });
  }
  grove.value.set = 0 as InstanceSet;
  if (made !== 0) {
    const freed = og.terrain.destroyInstances(world, made);
    og.assert.always(freed.ok, "the ending journey's grove is freed", { reason: freed.ok ? "" : freed.reason });
  }
  const placed = placeGrove(world);
  const set = og.terrain.createInstances(world, placed);
  og.assert.always(set.ok, "a new journey's grove is made again", { reason: set.ok ? "" : set.reason });
  if (!set.ok) return;
  for (const h of holders) {
    world.set(h, og.GroundCover, { instances: set.value });
    world.set(h, og.Collider, { instances: set.value });
  }
  Object.assign(grove.value, { set: set.value, glades: kindledShrines(world), copies: placed.byteLength / STRIDE });
  carveGrove(world);
}

/** The grove's kinds: the children of island/grove that draw and collide its set. */
function groveHolders(world: World): readonly Entity[] {
  const grove = world.find("island/grove");
  return grove === null ? [] : world.children(grove);
}

/** The kindled wayshrines, a bit each. */
function kindledShrines(world: World): number {
  let bits = 0;
  for (let i = 0; i < 32; i++) {
    const shrine = world.find(`shrine-${i}`);
    if (shrine === null) break;
    const state = world.get(shrine, Shrine);
    if (state.ok && state.value.kindled) bits |= 1 << i;
  }
  return bits;
}

export function sceneryFacts(world: World) {
  const grove = world.resource(Grove);
  return { groveCopies: grove.ok ? grove.value.copies : 0 };
}
