import { og, type World } from "@origingame/engine";
import { WorldExploration, applyWeather } from "./discovery.ts";
import { ExploreHud } from "./hud.tsx";
import { Shell, shellCommands, shellStates, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { Expedition, Explorer } from "./state.ts";
import { ExplorerTraversal } from "./traversal.ts";
import { buildIslandWorld, defineExploreInputs } from "./world.ts";

function exploreFacts(world: World) {
  const e = world.find("explorer");
  const t = e !== null ? world.get(e, og.Transform) : null;
  const cc = e !== null ? world.get(e, og.CharacterController) : null;
  const ex = e !== null ? world.get(e, Explorer) : null;
  const exp = world.resource(Expedition);
  const w = world.resource(og.Weather);
  return {
    tick: world.tick,
    x: t?.ok ? Number(t.value.position.x.toFixed(2)) : 0,
    y: t?.ok ? Number(t.value.position.y.toFixed(2)) : 0,
    z: t?.ok ? Number(t.value.position.z.toFixed(2)) : 0,
    grounded: cc?.ok && cc.value.grounded ? 1 : 0,
    gliding: ex?.ok && ex.value.gliding ? 1 : 0,
    stamina: ex?.ok ? Number(ex.value.stamina.toFixed(1)) : 0,
    discoveredCount: exp.ok ? exp.value.discoveredCount : 0,
    totalShrines: exp.ok ? exp.value.totalShrines : 0,
    grottoDiscovered: exp.ok && exp.value.grottoDiscovered ? 1 : 0,
    weatherKind: w.ok ? w.value.kind : "",
    semanticsQueried: exp.ok && exp.value.semanticsQueried ? 1 : 0,
    semanticSites: exp.ok ? exp.value.semanticSites : 0,
    semanticRoads: exp.ok ? exp.value.semanticRoads : 0,
    nearestSiteName: exp.ok ? exp.value.nearestSiteName : "",
  };
}

export default og.game({
  states: shellStates,
  resources: [Expedition],
  systems: [Shell, ExplorerTraversal, WorldExploration, ...og.systems.cameras],
  commands: {
    ...shellCommands,
    weather_next(world: World) {
      const exp = world.resource(Expedition);
      applyWeather(world, exp.ok ? exp.value.weatherIndex + 1 : 1);
    },
  },
  start(world) {
    defineExploreInputs(world);
    buildIslandWorld(world);
    startShell(world);
  },
  ui(world) {
    mountShell(world, ExploreHud);
  },
  facts: exploreFacts,
});
