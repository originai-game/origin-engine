import { og, type World } from "@origingame/engine";
import { CavernFoes, CavernShards } from "./cavern.ts";
import { buildCavernLevel, definePlatformerInputs } from "./level.ts";
import { RunnerControl } from "./runner.ts";
import { CavernRun, Runner } from "./state.ts";
import { UiRouter, gameCommands, gameStates, mountUi, startUi } from "./ui.tsx";

function platformerFacts(world: World) {
  const hero = world.find("hero");
  const t = hero !== null ? world.get(hero, og.Transform) : null;
  const pc = hero !== null ? world.get(hero, og.PlatformerController) : null;
  const r = hero !== null ? world.get(hero, Runner) : null;
  const run = world.resource(CavernRun);
  return {
    tick: world.tick,
    x: t?.ok ? Number(t.value.position.x.toFixed(2)) : 0,
    y: t?.ok ? Number(t.value.position.y.toFixed(2)) : 0,
    vx: pc?.ok ? Number(pc.value.velocity.x.toFixed(2)) : 0,
    vy: pc?.ok ? Number(pc.value.velocity.y.toFixed(2)) : 0,
    grounded: pc?.ok && pc.value.grounded ? 1 : 0,
    hp: r?.ok ? r.value.hp : 0,
    dashTicks: r?.ok ? r.value.dashTicks : 0,
    shards: run.ok ? run.value.shards : 0,
    totalShards: run.ok ? run.value.totalShards : 0,
    cratesBroken: run.ok ? run.value.cratesBroken : 0,
    foesDefeated: run.ok ? run.value.foesDefeated : 0,
  };
}

export default og.game({
  states: gameStates,
  resources: [CavernRun],
  systems: [UiRouter, RunnerControl, CavernShards, CavernFoes],
  commands: gameCommands,
  start(world) {
    definePlatformerInputs(world);
    buildCavernLevel(world);
    startUi(world);
  },
  ui: mountUi,
  facts: platformerFacts,
});
