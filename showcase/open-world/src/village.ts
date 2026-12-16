import { bool, defineResource, defineSystem, Entity, math, og, u32, type StreamState, type World } from "@origingame/engine";
import { LAMP_LUMINANCE } from "../lib/lamp.ts";
import { Island, islandTerrain } from "./island.ts";
import { Lodge } from "./lodge.ts";

/** The streaming group the village's furnishings load in (content/scenes/furnishings.ts). */
const FURNISHINGS = "furnishings";
/** Metres from the lodge's front door within which the furnishings are asked for, and past which they are let go. */
const FURNISH_NEAR = 20;
const FURNISH_FAR = 30;
/** A group's states, by the number the facts give them. */
const STREAM_STATES: readonly StreamState[] = ["unloaded", "queued", "loading", "resident", "failed"];
const RESIDENT = 3;

/**
 * The village the island's plots carry: its houses, their doors and the lamps along its roads; whether its
 * furnishings are asked for, their group's state (an index into STREAM_STATES), how often they arrived and the tick
 * they were let go.
 */
export const Village = defineResource("Village", {
  root: Entity(),
  roads: Entity(),
  houses: u32(0),
  doors: u32(0),
  lamps: u32(0),
  barePlots: u32(0),
  doorless: u32(0),
  furnishing: bool(false),
  furnishState: u32(0),
  furnishLoads: u32(0),
  releasedAt: u32(0),
});

/** The houses base/buildings/village lays on the cooked plots and the lamps base/scatter/roads lays along the cooked roads, both terrain-local: placed where the island stands. */
export function startVillage(world: World): void {
  const island = islandTerrain(world);
  if (island === null) return;
  const at = world.get(island.entity, og.Transform);
  const position = at.ok ? at.value.position : { x: 0, y: 0, z: 0 };
  const buildings = og.load.scene(world, "base/buildings/village");
  if (!buildings.ok) throw new Error(buildings.reason);
  const root = world.instantiate(buildings.value, { name: "village", position });
  if (!root.ok) throw new Error(root.reason);
  // The scene that declares the furnishings' streaming group.
  const furnishings = og.load.scene(world, "base/scenes/furnishings");
  if (!furnishings.ok) throw new Error(furnishings.reason);
  const scatter = og.load.scene(world, "base/scatter/roads");
  if (!scatter.ok) throw new Error(scatter.reason);
  const roads = world.instantiate(scatter.value, { name: "village/roads", position });
  if (!roads.ok) throw new Error(roads.reason);

  const village = world.resource(Village);
  if (!village.ok) return;
  village.value.root = root.value;
  village.value.roads = roads.value;
  const houses = world.children(root.value).filter((e) => (world.nameOf(e) ?? "").startsWith("plot-"));
  village.value.houses = houses.length;
  // Every plot the settlement laid stands a house (the cook warns, naming it, of one that cannot), each with a door.
  const isle = world.resource(Island);
  village.value.barePlots = isle.ok ? Math.max(0, isle.value.semanticPlots - houses.length) : 0;
  village.value.doorless = houses.filter((h) => !world.children(h).some((c) => world.get(c, og.Door).ok)).length;
  const doors = og.play.entitiesWith(world, "og.Door");
  village.value.doors = doors.ok ? doors.value.length : 0;
  const lampLights = world.children(roads.value).flatMap((e) => world.children(e).filter((c) => world.get(c, og.PointLight).ok));
  village.value.lamps = lampLights.length;
  // Place a small warm physically-scaled lantern flame nestled at the base of each hanging streetlamp cage.
  const bulbGeo = og.render.sphereGeometry(world, { radius: 0.065 });
  const bulbMat = og.render.standardMaterial(world, {
    color: { r: 0.95, g: 0.78, b: 0.48 },
    emissive: { r: 1, g: 0.74, b: 0.38 },
    emissiveIntensity: LAMP_LUMINANCE * 0.22,
    roughness: 0.3,
  });
  if (bulbGeo.ok && bulbMat.ok) {
    for (const light of lampLights) {
      const core = world.spawn({ parent: light, position: { x: 0, y: -0.05, z: 0 } });
      if (core.ok) world.insert(core.value, og.Mesh, { geometry: bulbGeo.value, material: bulbMat.value, castShadow: false, receiveShadow: false });
    }
  }
}

/** The village's furnishings are asked for as the explorer nears the lodge and let go as it leaves (og.stream). */
export const VillageStreaming = defineSystem(
  "VillageStreaming",
  { reads: [og.Transform, Lodge], writes: [Village] },
  (_q, _time, world) => {
    const village = world.resource(Village);
    const lodge = world.resource(Lodge);
    const explorer = world.find("explorer");
    const at = explorer === null ? null : world.get(explorer, og.Transform);
    if (!village.ok || !lodge.ok || !at?.ok) return;
    const v = village.value;
    const p = at.value.position;
    const away = math.sqrt((p.x - lodge.value.doorX) ** 2 + (p.z - lodge.value.doorZ) ** 2);
    if (!v.furnishing && away < FURNISH_NEAR) {
      const asked = og.stream.request(world, FURNISHINGS);
      og.assert.always(asked.ok, "the village's furnishings are a declared group", { reason: asked.ok ? "" : asked.reason });
      v.furnishing = true;
      og.assert.reachable("the village's furnishings are asked for as the explorer nears the lodge");
    } else if (v.furnishing && away > FURNISH_FAR) {
      og.stream.release(world, FURNISHINGS);
      v.furnishing = false;
      v.releasedAt = world.tick;
      og.assert.reachable("the village's furnishings are let go as the explorer leaves");
    }
    const status = og.stream.status(world, FURNISHINGS);
    const state = status.ok ? STREAM_STATES.indexOf(status.value.state) : 4;
    og.assert.always(state !== 4, "the village's furnishings never fail to stream", { reason: status.ok ? status.value.reason : status.reason });
    // Asked for and not yet resident: the furnishings' loading stage.
    if (v.furnishing && state !== RESIDENT && status.ok) {
      og.loading.stage(world, { id: FURNISHINGS, fraction: Math.min(1, Math.max(0, status.value.progress)), label: "world.furnishing" });
    }
    if (state === RESIDENT && v.furnishState !== RESIDENT) {
      v.furnishLoads += 1;
      og.assert.reachable("the village's furnishings are resident");
    }
    // A released group unloads at the next tick boundary.
    og.assert.always(v.furnishing || state !== RESIDENT || world.tick <= v.releasedAt + 1, "let go, the village's furnishings unload");
    v.furnishState = state;
  },
);

/** Whether the furnishings are asked for and not yet resident: the HUD shows their loading stage. */
export function furnishingStage(world: World): boolean {
  const village = world.resource(Village);
  return village.ok && village.value.furnishing && village.value.furnishState !== RESIDENT;
}

export function villageFacts(world: World) {
  const village = world.resource(Village);
  return {
    houses: village.ok ? village.value.houses : 0,
    doors: village.ok ? village.value.doors : 0,
    lamps: village.ok ? village.value.lamps : 0,
    barePlots: village.ok ? village.value.barePlots : 0,
    doorless: village.ok ? village.value.doorless : 0,
    furnishing: village.ok && village.value.furnishing ? 1 : 0,
    furnishState: village.ok ? village.value.furnishState : 0,
    furnishLoads: village.ok ? village.value.furnishLoads : 0,
  };
}
