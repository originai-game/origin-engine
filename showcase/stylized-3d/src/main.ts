// Sakura Shrine: stylized 3D NPR & deformable physics showcase.
import { og } from "@origingame/engine";
import { ShrineDirector, ShrineState, shrineCommands, shrineFacts, startShrine } from "./shrine.ts";
import { mountUi, screens, startUi, uiFacts } from "./ui.tsx";

export default og.game({
  tick: 60,
  seed: 7,
  states: screens.states,
  resources: [ShrineState],
  systems: [screens.router, ShrineDirector, ...og.systems.cameras],
  commands: { ...screens.commands, ...shrineCommands },
  start(world) {
    startShrine(world);
    startUi(world);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, shrineFacts(world), uiFacts(world)),
});
