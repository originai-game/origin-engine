// Aegis Outpost: Arctic tactical 3D command & volumetric operations showcase.
import { og } from "@origingame/engine";
import { OutpostDirector, OutpostState, outpostCommands, outpostFacts, startOutpost } from "./outpost.ts";
import { UiRouter, gameStates, mountUi, startUi, uiCommands, uiFacts } from "./ui.tsx";

export default og.game({
  tick: 60,
  seed: 19,
  states: gameStates,
  resources: [OutpostState],
  systems: [UiRouter, OutpostDirector, ...og.systems.cameras],
  commands: { ...uiCommands, ...outpostCommands },
  start(world) {
    startOutpost(world);
    startUi(world);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, outpostFacts(world), uiFacts(world)),
});
