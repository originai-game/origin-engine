// Sakura Shrine: stylized 3D vertical slice with live NPR Look switching,
// tiered mountain shrine exploration, Spirit Blade + Spirit Beam lantern
// cleansing, and the preserved Quayside workshop capture mode.
import { og } from "@origingame/engine";
import { ShrineDirector, ShrineState, shrineCommands, shrineFacts, startShrine } from "./shrine.ts";
import { mountUi, screens, startUi, uiFacts } from "./ui.tsx";
import { WorkshopDirector, workshopFacts } from "./workshop.ts";

export default og.game({
  tick: 60,
  seed: 7,
  states: screens.states,
  resources: [ShrineState],
  systems: [screens.router, WorkshopDirector, ShrineDirector, ...og.systems.rig],
  commands: { ...screens.commands, ...shrineCommands },
  start(world) {
    startShrine(world);
    startUi(world);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, workshopFacts(world) ?? shrineFacts(world), uiFacts(world)),
});
