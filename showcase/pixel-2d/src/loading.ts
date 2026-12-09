// The game's own loading report: the stages the start built, and done once
// the renderer has nothing left to compile or upload (og.loading.idle), so
// the first frame shown draws the whole cavern.
import { og, defineSystem, type World } from "@origingame/engine";
import { must } from "./state.ts";

export function startLoading(world: World): void {
  must(og.loading.stage(world, { id: "cavern", fraction: 1, label: "Emberwood Cavern" }));
}

/** Loading is done the first tick the renderer is idle. */
export const LoadingDone = defineSystem("LoadingDone", {}, (_q, _t, world) => {
  if (og.loading.status(world).done || !og.loading.idle(world)) return;
  must(og.loading.done(world));
  og.assert.reachable("loading is done");
});
