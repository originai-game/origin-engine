import { defineSystem, og, type World } from "@origingame/engine";
import { Investigation } from "./state.ts";
import { flowEntity } from "./story.ts";

/** Reports what the start of the case has loaded, stage by stage, for the loading screen. */
export function reportLoading(world: World, id: string, fraction: number): void {
  og.loading.stage(world, { id, fraction, label: og.i18n.t(world, "study.title") });
}

/** Ends the loading screen once the opening beat of the study holds on its choices. */
export const LoadingGate = defineSystem("LoadingGate", { reads: [og.FlowSegment], access: { resources: [Investigation] } }, (_q, _t, world) => {
  if (og.loading.status(world).done) return;
  const flow = flowEntity(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  if (!view || !view.held) return;
  og.loading.done(world);
  og.assert.reachable("the study finishes loading", { node: view.node });
});

/** Loading facts for tests. */
export function loadingFacts(world: World) {
  const status = og.loading.status(world);
  return { loadingDone: status.done ? 1 : 0, loadingStage: status.stage };
}
