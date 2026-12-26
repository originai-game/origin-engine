import { og, type World } from "@origingame/engine";
import { Helm, boatFacts, startBoat } from "./boat.ts";
import { Chase, ChaseCamera, startCamera } from "./camera.ts";
import { LampTurns, startCoast } from "./coast.ts";
import { must } from "./must.ts";
import { startScore } from "./score.ts";
import { startSea } from "./sea.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  resources: [Chase],
  systems: [screens.router, NewGame, LampTurns, Helm, ChaseCamera, ...og.systems.cameras],
  commands: screens.commands,
  commandHelp: screens.commandHelp,
  start(world: World) {
    must(og.render.applyQuality(world, "high"));
    startSea(world);
    startCoast(world);
    startBoat(world);
    startCamera(world);
    startScore(world);
    startUi(world);
  },
  ui: mountUi,
  facts: (world: World) => ({ tick: world.tick, ...boatFacts(world) }),
});
