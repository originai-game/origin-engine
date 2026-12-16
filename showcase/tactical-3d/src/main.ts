// Aegis Outpost: Arctic tactical 3D command & volumetric operations showcase.
import { og } from "@origingame/engine";
import { OutpostDirector, OutpostState, outpostCommands, outpostFacts, startOutpost } from "./outpost.ts";
import { screens } from "./screens.ts";
import { mountUi, startUi, uiFacts } from "./ui.tsx";

export default og.game({
  tick: 60,
  seed: 19,
  states: screens.states,
  resources: [OutpostState],
  systems: [screens.router, OutpostDirector, ...og.systems.cameras],
  commands: { ...screens.commands, ...outpostCommands },
  start(world) {
    startOutpost(world);
    startUi(world);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, outpostFacts(world), uiFacts(world)),
});
