import { og } from "@origingame/engine";
import { Shell, shellStates, shellCommands, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";

export default og.game({
  states: shellStates,
  systems: [Shell],
  commands: shellCommands,
  start(world) {
    // Initialize the game's world here, before startShell captures New game's reset point.
    startShell(world);
  },
  ui: mountShell,
});
