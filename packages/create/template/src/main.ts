import { og } from "@origingame/engine";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  systems: [screens.router, NewGame],
  commands: screens.commands,
  commandHelp: screens.commandHelp,
  // Who `og play "go:<where>"` moves, and with which action: name the player so. A car is { entity, steer, throttle, brake }.
  go: { entity: "hero", move: "move" },
  start(world) {
    // Initialize the game's world here, before startUi captures the reset point.
    startUi(world);
  },
  ui: mountUi,
});
