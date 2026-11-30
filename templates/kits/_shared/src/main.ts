import { og } from "@origingame/engine";
import { Shell, shellStates, startShell, sendShell, shellCommands } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { kit } from "./kit.ts";
import { mountKitHud } from "./kit-hud.tsx";

export default og.game({
  states: shellStates,
  resources: kit.resources,
  systems: [Shell, ...kit.systems],
  start(world) { kit.start(world); startShell(world); },
  ui(world) { const shell = mountShell(world); mountKitHud(world, shell.view); },
  commands: { ...shellCommands, kit_new: world => sendShell(world, "new"), ...kit.commands },
  facts: kit.facts,
});
