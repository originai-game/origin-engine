// Keep run-time handles until the reset has removed everything using them.
import { og, defineComponent, GraphAsset, Path, Sound, TilemapAsset, type AnyResource, type World } from "@origingame/engine";
import { must } from "./state.ts";

/** A handle made at run time (og.anim.graph, og.path.create, og.tilemap.create, og.audio.createSynthSound), held by an entity of its own so it outlives what used it (a felled slime's path). */
export const Made = defineComponent("CavernMade", { graph: GraphAsset(), path: Path(), map: TilemapAsset(), sound: Sound() });

/** Keep a run-time handle for the restart to free once nothing names it. A system calling it writes Made. */
export function freeOnRestart(world: World, handle: { graph?: number; path?: number; map?: number; sound?: number }): void {
  const e = must(world.spawn({}));
  must(world.insert(e, Made, handle as never));
}

function free(world: World, m: { graph: number; path: number; map: number; sound: number }): void {
  if (m.graph) must(og.anim.destroyGraph(world, m.graph as never));
  if (m.path) must(og.path.destroy(world, m.path as never));
  if (m.map) must(og.tilemap.destroy(world, m.map as never));
  if (m.sound) must(og.audio.destroySound(world, m.sound as never));
}

export function restartWith(start: (world: World) => void, resources: readonly AnyResource[]): (world: World) => void {
  return (world) => {
    const owners = [];
    for (const a of must(world.query({ with: [Made] })).archetypes()) for (let i = 0; i < a.count; i++) owners.push(a.entity(i));
    const handles = owners.map((e) => ({ ...must(world.get(e, Made)) }));
    must(og.resetWorld(world, resources));
    for (const m of handles) free(world, m);
    must(og.time.setScale(world, 1));
    start(world);
    og.assert.reachable("the cavern starts afresh");
  };
}
