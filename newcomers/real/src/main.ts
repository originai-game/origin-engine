import { og } from "@origingame/engine";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  systems: [screens.router, NewGame],
  commands: screens.commands,
  commandHelp: screens.commandHelp,
  start(world) {
    // Initialize the game's world here, before startUi captures the reset point.
    startUi(world);
  },
  ui: mountUi,
});
