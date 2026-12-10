import { defineSystem, og, type World } from "@origingame/engine";

/** The island's start reported as a loading stage; the loader lifts once the first frame would draw the whole scene. */
export function startLoading(world: World): void {
  og.loading.stage(world, { id: "island", fraction: 1, label: "Vaelen Reach" });
}

/** Lifts the loading screen once the renderer is idle: presentation only, nothing in the world reads it. */
export const LoadingGate = defineSystem("LoadingGate", { writes: [] }, (_q, _time, world) => {
  if (og.loading.status(world).done || !og.loading.idle(world)) return;
  og.loading.done(world);
});
