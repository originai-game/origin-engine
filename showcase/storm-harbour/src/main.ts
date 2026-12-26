import { og, type World } from "@origingame/engine";
import { Helm, boatFacts, startBoat } from "./boat.ts";
import { Chase, ChaseCamera, startCamera } from "./camera.ts";
import { LampTurns, startCoast } from "./coast.ts";
import { Work, missionFacts, startMission } from "./mission.ts";
import { Mission } from "./mission-state.ts";
import { must } from "./must.ts";
import { People, startPeople } from "./people.ts";
import { Pilot } from "./pilot.ts";
import { startScore } from "./score.ts";
import { startSea } from "./sea.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";
import { Wreck, startWreck } from "./wreck.ts";

export default og.game({
  states: screens.states,
  resources: [Chase, Mission, Pilot],
  systems: [screens.router, NewGame, LampTurns, Helm, People, Wreck, Work, ChaseCamera, ...og.systems.cameras],
  commands: { ...screens.commands, pilot: (world, args) => { must(world.resource(Pilot)).on = args[0] !== "off"; } },
  commandHelp: { ...screens.commandHelp, pilot: { usage: "[off]", doc: "Let the pilot steer: out, alongside each man, and home." } },
  start(world: World) {
    must(og.render.applyQuality(world, "high"));
    startSea(world);
    startCoast(world);
    startBoat(world);
    startWreck(world);
    startPeople(world);
    startMission(world);
    startCamera(world);
    startScore(world);
    startUi(world);
    // Everything the night draws is loaded: compile it behind the title.
    og.render.compile(world);
  },
  ui: mountUi,
  facts: (world: World) => ({ tick: world.tick, ...missionFacts(world), ...boatFacts(world) }),
});
