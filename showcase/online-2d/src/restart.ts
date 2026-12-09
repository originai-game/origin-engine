// Back to the title starts the game again as a launch does: every entity
// goes, the game's resources return to their defaults, the random stream to
// its seed's first draw, and the start runs again (asking the platform and
// the save slot anew), so the world is a fresh start's (the `restart`
// playtest holds it to that).
import { og, type AnyResource, type World } from "@origingame/engine";
import { must } from "./state.ts";

export function restartWith(start: (world: World) => void, resources: readonly AnyResource[]): (world: World) => void {
  return (world) => {
    // Every entity first, then each despawned: a despawn outside a system ends the views it came from.
    const all = must(world.query()).archetypes().flatMap((a) => Array.from({ length: a.count }, (_, i) => a.entity(i)));
    for (const e of all) if (world.alive(e)) must(world.despawn(e));
    for (const r of resources) {
      const value = must(world.resource(r)) as Record<string, unknown>;
      for (const [name, spec] of Object.entries(r.fields as Record<string, { default: unknown }>)) value[name] = spec.default;
    }
    must(world.resource(og.Rng)).reset();
    start(world);
    og.assert.reachable("the farm starts afresh");
  };
}
