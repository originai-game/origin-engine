import { defineResource, defineSystem, f32, og, u32, type World } from "@origingame/engine";
import type { Settlement } from "./island.ts";
import { traveller } from "./traveller.ts";
import { LAMP_INTENSITY } from "../lib/lamp.ts";

/** The island's roads as the generator laid them, and where the pilgrim walking the first one has got to. */
export const Roads = defineResource("Roads", { roads: u32(0), length: f32(0), pilgrimLaps: u32(0), explorerOffRoad: f32(0) });

/** A pilgrim walking the first road on an og.PathFollower. */
export function startRoads(world: World, { roads }: Settlement): void {
  const state = world.resource(Roads);
  if (state.ok) state.value.roads = roads.length;
  const first = roads[0];
  if (first === undefined) return;
  const path = og.path.create(world, { points: first.stations.map((s) => s.position), kind: "catmullRom" });
  if (!path.ok) throw new Error(path.reason);
  const length = og.path.length(world, path.value);
  if (state.ok && length.ok) state.value.length = length.value;
  const pilgrim = world.spawn({ name: "pilgrim" });
  if (!pilgrim.ok) return;
  const speed = 1.4;
  world.insert(pilgrim.value, og.PathFollower, { path: path.value, speed, align: true, loop: true });
  const body = traveller(world, pilgrim.value, "pilgrim/body", 0.95);
  og.anim.setParams(world, body, { speed: speed / 0.95 });
  const lamp = world.spawn({ name: "pilgrim/lamp", parent: pilgrim.value, position: { x: 0.35, y: 1.2, z: 0.3 } });
  if (lamp.ok) world.insert(lamp.value, og.PointLight, { color: { r: 1, g: 0.72, b: 0.4 }, intensity: LAMP_INTENSITY * 0.1, distance: 8 });
}

/** The pilgrim's laps of the first road, and how far the explorer strays from it. */
export const RoadWatch = defineSystem(
  "RoadWatch",
  { reads: [og.PathFollower, og.Transform], writes: [Roads] },
  (_q, _time, world) => {
    const roads = world.resource(Roads);
    const pilgrim = world.find("pilgrim");
    const follower = pilgrim === null ? null : world.get(pilgrim, og.PathFollower);
    if (!roads.ok || !follower?.ok) return;
    const laps = Math.floor(follower.value.distance / Math.max(1, roads.value.length));
    og.assert.always(follower.value.distance >= 0 && follower.value.distance <= roads.value.length + 0.01, "the pilgrim stays on the road", { distance: follower.value.distance });
    og.assert.sometimes(follower.value.distance > 1, "the pilgrim walks the road");
    roads.value.pilgrimLaps = laps;
    const explorer = world.find("explorer");
    const at = explorer === null ? null : world.get(explorer, og.Transform);
    const near = at?.ok ? og.path.nearest(world, follower.value.path, at.value.position) : null;
    if (near?.ok) roads.value.explorerOffRoad = near.value.distance;
  },
);

export function roadFacts(world: World) {
  const roads = world.resource(Roads);
  const pilgrim = world.find("pilgrim");
  const follower = pilgrim === null ? null : world.get(pilgrim, og.PathFollower);
  return {
    roads: roads.ok ? roads.value.roads : 0,
    pilgrimDistance: follower?.ok ? Math.round(follower.value.distance * 10) / 10 : 0,
    explorerOffRoad: roads.ok ? Math.round(roads.value.explorerOffRoad) : 0,
  };
}
