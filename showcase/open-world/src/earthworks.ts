import { bool, defineResource, defineSystem, Entity, f32, Geometry, InstanceSet, Material, math, og, u32, type TerrainSample, type World } from "@origingame/engine";
import { Island, ISLAND_SPACING, islandTerrain } from "./island.ts";
import { relicRow } from "./relics.ts";
import { Expedition, Shrine } from "./shrines.ts";
import { Skies } from "./weather.ts";
import { LAMP_INTENSITY } from "../lib/lamp.ts";

/** Where the barrow is sought: the meadow west of the hearth's crossroads; it stands on the first wild, gentle ground near. */
const BARROW_NEAR = { x: -6, z: -28 };
/** Metres round the barrow that must be wild ground (grass or rock, no paving) and gentler than BARROW_SLOPE degrees. */
const BARROW_CLEAR = 3.5;
const BARROW_SLOPE = 16;
/** Ticks the use action is held on the barrow to dig it. */
const DIG_HOLD = 50;
/** The pit: metres lowered at its middle, its radius and the share of it over which it fades out. */
const PIT = { depth: 1.1, radius: 2.2, falloff: 0.6 };
/** The terrain layer the dug ground is painted with: the island's bare earth, the roads' paving. */
const EARTH_LAYER = 2;
/** The cairn's stones: lattice metres about the barrow's middle and their scale. */
const STONES = [
  { x: 0, z: 0, scale: 0.42 },
  { x: 1.1, z: 0.3, scale: 0.3 },
  { x: -0.9, z: 0.6, scale: 0.34 },
  { x: 0.2, z: -1.1, scale: 0.28 },
  { x: -0.6, z: -0.8, scale: 0.3 },
  { x: 0.9, z: -0.7, scale: 0.26 },
];
/** The kind the cairn's stones are drawn as. */
const STONE = 1;
/** Half the cairn's lattice: samples from its first to the barrow's middle. */
const CAIRN_HALF = 3;
/** The sunken court a kindled wayshrine opens round its foot while the explorer stands in its ward: its ring of flagstones and how far below the shrine's foot it lies. */
const COURT = { inner: 2, outer: 3.6, sink: 0.35 };

/**
 * The island's earthworks: the barrow the explorer digs (og.terrain.edit lowers the ground and paints it earth,
 * the cairn's instance set is freed) and the court a kindled wayshrine opens (og.terrain.stamp) and closes
 * (og.terrain.unstamp) round the explorer.
 */
export const Earthworks = defineResource("Earthworks", {
  /** Where the barrow stands (start finds it). */
  barrowX: f32(0),
  barrowZ: f32(0),
  barrow: Entity(),
  cairn: Entity(),
  cairnSet: InstanceSet(),
  cairnStones: u32(0),
  capstone: Entity(),
  dug: bool(false),
  /** The ground at the barrow's middle before it was dug, and as it is now. */
  groundBefore: f32(0),
  ground: f32(0),
  /** The layer that shows at the barrow's middle now. */
  layer: u32(0),
  /** How far over the ground at the barrow's middle a ray down meets its collider. */
  colliderGap: f32(0),
  /** The capstone's height over the ground under it, and how far it has fallen since the barrow was raised. */
  capstoneRest: f32(0),
  capstoneStart: f32(0),
  capstoneFall: f32(0),
  /** The open court: the wayshrine it is round, its stamp, its flagstones, the ground in it before it opened and now. */
  courtShrine: Entity(),
  courtRing: Geometry(),
  courtFlags: Material(),
  /** The wayshrine whose court last opened, kept once it closes. */
  courtAt: Entity(),
  courtStamp: u32(0),
  court: Entity(),
  courtBefore: f32(0),
  courtGround: f32(0),
  courtOpens: u32(0),
  courtCloses: u32(0),
  /** The earth layer's look as start found it, whether rain has it wet now, and its roughness as og.terrain.layer reads it back. */
  dryR: f32(1),
  dryG: f32(1),
  dryB: f32(1),
  dryRoughness: f32(0.9),
  wet: bool(false),
  wets: u32(0),
  earthRoughness: f32(0),
});

function sampleIsland(world: World, x: number, z: number): TerrainSample | null {
  const island = islandTerrain(world);
  if (island === null) return null;
  const at = world.get(island.entity, og.Transform);
  const hit = og.terrain.sample(world, { data: island.data, origin: at.ok ? at.value.position : { x: 0, y: 0, z: 0 }, x, z });
  return hit.ok ? hit.value : null;
}

function heightAt(world: World, x: number, z: number): number {
  return sampleIsland(world, x, z)?.height ?? 0;
}

/** The first spot, ring by ring out from BARROW_NEAR, whose ground and round it is wild and gentle. */
function siteBarrow(world: World): { x: number; z: number } {
  const wild = (x: number, z: number) => {
    const at = sampleIsland(world, x, z);
    return at !== null && at.layer < EARTH_LAYER && at.slope < BARROW_SLOPE;
  };
  const clear = (x: number, z: number) => {
    if (!wild(x, z)) return false;
    for (let k = 0; k < 12; k++) {
      const a = (k / 12) * Math.PI * 2;
      if (!wild(x + math.cos(a) * BARROW_CLEAR, z + math.sin(a) * BARROW_CLEAR)) return false;
    }
    return true;
  };
  for (let ring = 0; ring <= 20; ring++) {
    const r = ring * 2;
    const around = ring === 0 ? 1 : 8 * ring;
    for (let k = 0; k < around; k++) {
      const a = (k / around) * Math.PI * 2;
      // Snap to a sample so the pit's middle is the edit's deepest.
      const x = Math.round((BARROW_NEAR.x + math.cos(a) * r) / ISLAND_SPACING) * ISLAND_SPACING;
      const z = Math.round((BARROW_NEAR.z + math.sin(a) * r) / ISLAND_SPACING) * ISLAND_SPACING;
      if (clear(x, z)) return { x, z };
    }
  }
  og.assert.unreachable("the island has wild, gentle ground for the barrow");
  return BARROW_NEAR;
}

/** Where the barrow stands. */
export function barrowAt(world: World): { x: number; z: number } {
  const state = world.resource(Earthworks);
  return state.ok ? { x: state.value.barrowX, z: state.value.barrowZ } : BARROW_NEAR;
}

/** The barrow: its cairn (an instance set of stones), its capstone (a body resting on the ground) and what is held to dig it. */
export function startEarthworks(world: World): void {
  const state = world.resource(Earthworks);
  if (!state.ok) return;
  const e = state.value;
  const ring = og.render.ringGeometry(world, { innerRadius: COURT.inner, outerRadius: COURT.outer, thetaSegments: 40 });
  if (!ring.ok) throw new Error(ring.reason);
  const flagsDiff = og.load.texture(world, "base/textures/village-stone-diff");
  const flagsNor = og.load.texture(world, "base/textures/village-stone-nor");
  const flags = og.render.standardMaterial(world, {
    ...(flagsDiff.ok ? { map: flagsDiff.value } : {}),
    ...(flagsNor.ok ? { normalMap: flagsNor.value } : {}),
    color: { r: 0.76, g: 0.73, b: 0.68 },
    roughness: 0.85,
  });
  if (!flags.ok) throw new Error(flags.reason);
  e.courtRing = ring.value;
  e.courtFlags = flags.value;
  const island = islandTerrain(world);
  const earth = island === null ? null : og.terrain.layer(world, island.data, EARTH_LAYER);
  if (earth?.ok) {
    const color = earth.value.color ?? { r: 1, g: 1, b: 1 };
    Object.assign(e, { dryR: color.r, dryG: color.g, dryB: color.b, dryRoughness: earth.value.roughness ?? DRY_ROUGHNESS });
    e.earthRoughness = e.dryRoughness;
  }
  const BARROW = siteBarrow(world);
  Object.assign(e, { barrowX: BARROW.x, barrowZ: BARROW.z });
  const ground = heightAt(world, BARROW.x, BARROW.z);
  e.groundBefore = ground;
  e.ground = ground;
  // Held from half a metre over the ground, where the explorer's sight reaches it over the stones.
  const barrow = world.spawn({ name: "barrow", position: { x: BARROW.x, y: ground + 0.5, z: BARROW.z } });
  if (!barrow.ok) throw new Error(barrow.reason);
  world.insert(barrow.value, og.Interactable, { holdTicks: DIG_HOLD });
  e.barrow = barrow.value;
  raiseCairn(world);

  // The capstone lies by the cairn, inside the pit's full depth.
  const box = og.render.boxGeometry(world, { width: 0.8, height: 0.2, depth: 0.5 });
  const rockDiff = og.load.texture(world, "base/terrain/textures/rock_face_03_grey_1k");
  const rockNor = og.load.texture(world, "base/terrain/textures/rock_face_03_nor_gl_1k");
  const slate = og.render.standardMaterial(world, {
    ...(rockDiff.ok ? { map: rockDiff.value } : {}),
    ...(rockNor.ok ? { normalMap: rockNor.value } : {}),
    color: { r: 0.58, g: 0.56, b: 0.52 },
    roughness: 0.85,
  });
  const cx = BARROW.x + 0.3;
  const stone = world.spawn({ name: "barrow-capstone", position: { x: cx, y: heightAt(world, cx, BARROW.z) + 0.12, z: BARROW.z } });
  if (stone.ok && box.ok && slate.ok) {
    world.insert(stone.value, og.RigidBody, { kind: "dynamic", linearDamping: 0.4, angularDamping: 0.6 });
    world.insert(stone.value, og.Collider, { shape: "box", size: { x: 0.8, y: 0.2, z: 0.5 }, friction: 0.9, layers: 8 });
    world.insert(stone.value, og.Velocity, {});
    world.insert(stone.value, og.Mesh, { geometry: box.value, material: slate.value, castShadow: true });
    e.capstone = stone.value;
    e.capstoneStart = heightAt(world, cx, BARROW.z) + 0.12;
  }
}

/** The cairn's stones in og.procgen.place's layout, standing on the ground as it is, in `barrow-cairn`'s frame. */
function placeCairn(world: World): { instances: Uint8Array; count: number } {
  const BARROW = barrowAt(world);
  const side = CAIRN_HALF * 2 + 1;
  const heights = new Float32Array(side * side);
  for (let r = 0; r < side; r++) {
    for (let c = 0; c < side; c++) heights[r * side + c] = heightAt(world, BARROW.x - CAIRN_HALF + c, BARROW.z - CAIRN_HALF + r);
  }
  const pins = STONES.map((s, i) => ({
    position: { x: CAIRN_HALF + s.x, y: -0.08, z: CAIRN_HALF + s.z },
    quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, i * 1.3),
    scale: s.scale,
    kind: STONE,
  }));
  const placed = og.procgen.place({ spacingX: 1, spacingZ: 1, columns: side, rows: side, heights, edits: [{ kind: "pin", pins }] });
  if (!placed.ok) throw new Error(placed.reason);
  return placed.value;
}

/** The cairn's stones as an instance set, drawn by `barrow-cairn`. */
function raiseCairn(world: World): void {
  const BARROW = barrowAt(world);
  const state = world.resource(Earthworks);
  if (!state.ok) return;
  const placed = placeCairn(world);
  const set = og.terrain.createInstances(world, placed.instances);
  if (!set.ok) throw new Error(set.reason);
  // Placed copies stand in metres from the lattice's first sample.
  const cairn = world.spawn({ name: "barrow-cairn", position: { x: BARROW.x - CAIRN_HALF, y: 0, z: BARROW.z - CAIRN_HALF } });
  const boulder = og.load.gltf(world, "base/models/boulder");
  if (!cairn.ok || !boulder.ok) return;
  world.insert(cairn.value, og.GroundCover, { instances: set.value, kind: STONE });
  world.insert(cairn.value, og.CoverModel, { model: boulder.value, sway: 0 });
  Object.assign(state.value, { cairn: cairn.value, cairnSet: set.value, cairnStones: placed.count });
}

/**
 * A new journey, after its restore: the cairn lets go of the set the restored world names, `made` (the set the
 * ending journey drew, 0 once dug) is freed, and the restored barrow's cairn is made again in a new set.
 */
export function remakeCairn(world: World, made: InstanceSet): void {
  const state = world.resource(Earthworks);
  if (!state.ok || state.value.cairn === 0) return;
  const e = state.value;
  world.set(e.cairn, og.GroundCover, { instances: 0 as InstanceSet });
  e.cairnSet = 0 as InstanceSet;
  if (made !== 0) {
    const freed = og.terrain.destroyInstances(world, made);
    og.assert.always(freed.ok, "the ending journey's cairn is freed", { reason: freed.ok ? "" : freed.reason });
  }
  if (e.dug) return;
  const placed = placeCairn(world);
  const set = og.terrain.createInstances(world, placed.instances);
  og.assert.always(set.ok, "a new journey's cairn is made again", { reason: set.ok ? "" : set.reason });
  if (!set.ok) return;
  world.set(e.cairn, og.GroundCover, { instances: set.value });
  Object.assign(e, { cairnSet: set.value, cairnStones: placed.count });
}

/**
 * The barrow dug: the ground under it lowered into a pit and painted bare earth, the cairn taken down (its set is
 * freed between ticks by `clear_cairn`) and the relic it covered left lying in the pit, unless the journal says it
 * was gathered.
 */
export function digBarrow(world: World, relic: boolean): void {
  const BARROW = barrowAt(world);
  const state = world.resource(Earthworks);
  const island = islandTerrain(world);
  if (!state.ok || island === null || state.value.dug) return;
  const e = state.value;
  const at = world.get(island.entity, og.Transform);
  const origin = at.ok ? at.value.position : { x: 0, y: 0, z: 0 };
  const center = { x: BARROW.x, y: 0, z: BARROW.z };
  const lowered = og.terrain.edit(world, island.data, { mode: "lower", origin, center, radius: PIT.radius, strength: PIT.depth, falloff: PIT.falloff });
  og.assert.always(lowered.ok, "the barrow's ground is lowered", { reason: lowered.ok ? "" : lowered.reason });
  const painted = og.terrain.edit(world, island.data, { mode: "paint", origin, center, radius: PIT.radius + 0.6, strength: 1, falloff: 0.3, layer: EARTH_LAYER });
  og.assert.always(painted.ok, "the barrow's ground is painted earth", { reason: painted.ok ? "" : painted.reason });
  e.dug = true;
  world.set(e.barrow, og.Interactable, { disabled: true });
  if (e.cairn !== 0) world.despawn(e.cairn);
  e.cairn = 0 as Entity;
  og.commands.schedule(world, "0:clear_cairn");
  if (!relic) return;
  const lantern = og.load.gltf(world, "base/models/lantern");
  const torc = world.spawn({ name: "relic-torc", position: { x: BARROW.x, y: e.groundBefore - PIT.depth + 0.05, z: BARROW.z } });
  og.assert.always(torc.ok, "the dug barrow's torc lies in its pit", { reason: torc.ok ? "" : torc.reason });
  if (!torc.ok) return;
  if (lantern.ok) world.instantiate(lantern.value, { name: "relic-torc/lantern", parent: torc.value });
  world.insert(torc.value, og.ItemStack, { item: relicRow(world, "torc"), count: 1 });
  world.insert(torc.value, og.Pickup, { partial: true });
  world.insert(torc.value, og.Collider, { shape: "sphere", radius: 1.1, offset: { x: 0, y: 0.6, z: 0 }, sensor: true, layers: 4, mask: 2 });
  const glow = world.spawn({ name: "relic-torc/glow", parent: torc.value, position: { x: 0, y: 0.7, z: 0 } });
  if (glow.ok) world.insert(glow.value, og.PointLight, { color: { r: 1, g: 0.78, b: 0.3 }, intensity: LAMP_INTENSITY, distance: 7 });
}

/** Between ticks: the cairn's instance set, which nothing draws any more, is freed. */
export const earthworksCommands = {
  clear_cairn(world: World) {
    const state = world.resource(Earthworks);
    if (!state.ok || state.value.cairnSet === 0) return;
    const set = state.value.cairnSet;
    state.value.cairnSet = 0 as typeof set;
    state.value.cairnStones = 0;
    const freed = og.terrain.destroyInstances(world, set);
    og.assert.always(freed.ok, "the cairn's instance set is freed", { reason: freed.ok ? "" : freed.reason });
    if (!freed.ok) return;
    og.assert.reachable("the cairn over the barrow is taken down");
  },
};

/** Holding use on the barrow digs it; the pit, its paint and the capstone in it are read back each tick. */
export const BarrowDig = defineSystem(
  "BarrowDig",
  {
    reads: [og.Interacted, og.Terrain, og.Transform, og.Collider, Island],
    writes: [Earthworks, og.Transform, og.Model, og.Interactable, og.ItemStack, og.Pickup, og.Collider, og.PointLight],
    after: ["og.interact"],
  },
  (_q, _time, world) => {
    const state = world.resource(Earthworks);
    if (!state.ok) return;
    const e = state.value;
    for (const used of world.events(og.Interacted)) {
      if (used.target !== e.barrow || e.dug) continue;
      digBarrow(world, true);
      og.assert.reachable("the explorer digs up the barrow");
    }
    const BARROW = barrowAt(world);
    const middle = sampleIsland(world, BARROW.x, BARROW.z);
    if (middle !== null) {
      e.ground = middle.height;
      e.layer = middle.layer;
      const ray = og.physics.castRay(world, { origin: { x: BARROW.x, y: middle.height + 5, z: BARROW.z }, direction: { x: 0, y: -1, z: 0 }, maxDistance: 20, filter: { mask: 1 } });
      e.colliderGap = ray.ok && ray.value !== null ? ray.value.point.y - middle.height : 99;
    }
    const stone = e.capstone === 0 ? null : world.get(e.capstone, og.Transform);
    if (stone?.ok) {
      const p = stone.value.position;
      e.capstoneRest = p.y - heightAt(world, p.x, p.z);
      e.capstoneFall = e.capstoneStart - p.y;
      og.assert.always(e.capstoneRest > -0.2, "the barrow's capstone never sinks into the ground", { rest: e.capstoneRest });
    }
    if (e.dug) og.assert.sometimes(e.ground < e.groundBefore - PIT.depth * 0.9 && e.layer === EARTH_LAYER, "the barrow's pit is dug and bare");
  },
);

/** A kindled wayshrine's court sinks open round its foot while the explorer stands in its ward, and closes behind it. */
export const ShrineCourt = defineSystem(
  "ShrineCourt",
  {
    reads: [Expedition, Shrine, og.Terrain, og.Transform, Island],
    writes: [Earthworks, og.Transform, og.Mesh],
    after: ["ShrineKindling"],
  },
  (_q, _time, world) => {
    const state = world.resource(Earthworks);
    const exp = world.resource(Expedition);
    const island = islandTerrain(world);
    if (!state.ok || !exp.ok || island === null) return;
    const e = state.value;
    const at = exp.value.atShrine;
    const shrine = at === 0 ? null : world.get(at, Shrine);
    const wanted = shrine?.ok === true && shrine.value.kindled ? at : (0 as Entity);
    const shown = wanted !== 0 ? wanted : e.courtAt;
    const foot = shown === 0 ? null : world.get(shown, og.Transform);
    if (foot?.ok) e.courtGround = heightAt(world, foot.value.position.x + (COURT.inner + COURT.outer) / 2, foot.value.position.z);
    if (e.courtShrine === wanted) return;
    if (e.courtShrine !== 0) {
      const closed = og.terrain.unstamp(world, island.data, e.courtStamp);
      og.assert.always(closed.ok, "a wayshrine's court closes", { reason: closed.ok ? "" : closed.reason });
      if (e.court !== 0) world.despawn(e.court);
      Object.assign(e, { courtShrine: 0, courtStamp: 0, court: 0 });
      e.courtCloses += 1;
    }
    if (wanted === 0 || !foot?.ok) return;
    e.courtAt = wanted;
    const where = foot.value.position;
    const position = { x: where.x, y: where.y - COURT.sink, z: where.z };
    const quaternion = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2);
    const isl = world.get(island.entity, og.Transform);
    e.courtBefore = e.courtGround;
    const opened = og.terrain.stamp(world, {
      data: island.data,
      origin: isl.ok ? isl.value.position : { x: 0, y: 0, z: 0 },
      geometry: e.courtRing,
      meshPosition: position,
      meshQuaternion: quaternion,
      mode: "carve",
      depth: 0.05,
    });
    og.assert.always(opened.ok, "a kindled wayshrine's court opens", { reason: opened.ok ? "" : opened.reason });
    if (!opened.ok) return;
    const court = world.spawn({ name: "shrine-court", position, quaternion });
    if (court.ok) world.insert(court.value, og.Mesh, { geometry: e.courtRing, material: e.courtFlags, receiveShadow: true });
    Object.assign(e, { courtShrine: wanted, courtStamp: opened.value.stamp, court: court.ok ? court.value : 0 });
    e.courtOpens += 1;
    og.assert.reachable("a kindled wayshrine's court opens round the explorer");
  },
);

/** A layer's roughness when its desc leaves it out. */
const DRY_ROUGHNESS = 0.9;
/** The weathers that wet the ground. */
const WETTING = ["rain", "storm", "gale"];
/** Wet earth: its colour's share of the dry one, and its roughness. */
const WET = { shade: 0.55, roughness: 0.3 };

/** Rain wets the island's earth (its paving and the dug pit): the layer darkens and shines, and dries as the rain stops. */
export const WetEarth = defineSystem(
  "WetEarth",
  { reads: [Skies, og.Terrain, Island], writes: [Earthworks] },
  (_q, _time, world) => {
    const state = world.resource(Earthworks);
    const skies = world.resource(Skies);
    const island = islandTerrain(world);
    if (!state.ok || !skies.ok || island === null) return;
    const e = state.value;
    const wet = WETTING.includes(skies.value.weatherKind);
    const roughness = wet ? WET.roughness : e.dryRoughness;
    const now = og.terrain.layer(world, island.data, EARTH_LAYER);
    if (!now.ok) return;
    // The look is set again whenever it is not the weather's: as the weather turns, and after a restore.
    if (Math.abs((now.value.roughness ?? DRY_ROUGHNESS) - roughness) > 1e-4) {
      const shade = wet ? WET.shade : 1;
      const color = { r: e.dryR * shade, g: e.dryG * shade, b: e.dryB * shade };
      const set = og.terrain.setLayer(world, island.data, EARTH_LAYER, { ...now.value, color, roughness });
      og.assert.always(set.ok, "the earth layer takes the weather's look", { reason: set.ok ? "" : set.reason });
      const back = og.terrain.layer(world, island.data, EARTH_LAYER);
      e.earthRoughness = back.ok ? (back.value.roughness ?? DRY_ROUGHNESS) : 0;
      og.assert.always(Math.abs(e.earthRoughness - roughness) < 1e-4, "the earth layer reads back as the weather set it");
    }
    if (wet && !e.wet) {
      e.wets += 1;
      og.assert.reachable("rain wets the island's earth");
    }
    e.wet = wet;
  },
);

export function earthworksFacts(world: World) {
  const state = world.resource(Earthworks);
  const e = state.ok ? state.value : null;
  const round = (v: number) => Math.round(v * 100) / 100;
  const explorer = world.find("explorer");
  const me = explorer === null ? null : world.get(explorer, og.Interactor);
  const body = explorer === null ? null : world.get(explorer, og.Transform);
  return {
    barrowFocus: e !== null && me?.ok === true && me.value.focus === e.barrow && e.barrow !== 0 ? 1 : 0,
    dug: e?.dug ? 1 : 0,
    pitDepth: e === null ? 0 : round(e.groundBefore - e.ground),
    pitLayer: e?.layer ?? 0,
    colliderGap: e === null ? 0 : round(e.colliderGap),
    capstoneRest: e === null ? 0 : round(e.capstoneRest),
    capstoneFall: e === null ? 0 : round(e.capstoneFall),
    cairnStones: e?.cairnStones ?? 0,
    torc: world.find("relic-torc") === null ? 0 : 1,
    courtOpen: e !== null && e.courtShrine !== 0 ? 1 : 0,
    courtDrop: e === null ? 0 : round(e.courtBefore - e.courtGround),
    courtOpens: e?.courtOpens ?? 0,
    courtCloses: e?.courtCloses ?? 0,
    // How far below the barrow's undug ground the explorer stands (down in the pit when positive).
    explorerDepth: e === null || !body?.ok ? 0 : e.groundBefore - body.value.position.y,
    earthWet: e?.wet ? 1 : 0,
    earthRoughness: e === null ? 0 : round(e.earthRoughness),
  };
}
