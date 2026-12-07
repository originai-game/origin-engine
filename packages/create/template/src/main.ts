import { og } from "@origingame/engine";
import { UiRouter, gameCommands, gameStates, mountUi, startUi } from "./ui.tsx";

export default og.game({
  states: gameStates,
  systems: [UiRouter],
  commands: gameCommands,
  start(world) {
    // Initialize the game's world here, before startUi captures the reset point.
    startUi(world);
  },
  ui: mountUi,
});
