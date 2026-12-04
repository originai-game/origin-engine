import { og } from "@origingame/engine";
import { Shell, shellStates, shellCommands, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { buildGame, facts, gameCommands, gameResources, gameSystems } from "./game.ts";

export default og.game({
  states: shellStates,
  resources: gameResources,
  systems: [Shell, ...gameSystems],
  commands: { ...shellCommands, ...gameCommands },
  start(world) {
    buildGame(world);
    startShell(world);
  },
  ui: mountShell,
  facts,
});
