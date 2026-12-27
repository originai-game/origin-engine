// The walker's fog of war (og.sight): a map over the floor, a screen that
// hides what stands behind it, and the foe asked about every tick.
import { og, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const WALKERS = 1;
const OTHERS = 2;

export function startSight(world: World, walker: Entity): void {
  const map = must(world.spawn({ name: "sight-map" }));
  must(world.insert(map, og.Volume, { size: { x: 26, y: 1, z: 26 } }));
  must(world.insert(map, og.SightMap, { cell: 0.5, team: WALKERS, drawn: false }));
  must(world.insert(walker, og.Sight, { team: WALKERS, radius: 7 }));
  const screen = must(world.spawn({ name: "screen", position: { x: 6, y: 0, z: -6 } }));
  must(world.insert(screen, og.Volume, { size: { x: 3, y: 2, z: 1 } }));
  must(world.insert(screen, og.SightBlocker, {}));
}

export function sightFacts(world: World) {
  const at = must(world.get(world.find("foe")!, og.Transform)).position;
  return {
    foeSeen: must(og.sight.visible(world, WALKERS, at)) ? 1 : 0,
    foeExplored: must(og.sight.explored(world, WALKERS, at)) ? 1 : 0,
    foeSeenByOthers: must(og.sight.visible(world, OTHERS, at)) ? 1 : 0,
  };
}
