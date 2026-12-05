import { og, type World } from "@origingame/engine";
import type { UiChild } from "@origingame/engine/ui";
import { Shell, shellStates, startShell, sendShell, shellCommands } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { warmKitSfx, warmKitVfx } from "./kit-support.ts";
import { kit } from "./kit.ts";
import * as kitHud from "./kit-hud.tsx";

// Only kits with on-screen controls supply the stage's touch lane.
const touch = (kitHud as { renderKitTouch?: (world: World) => UiChild }).renderKitTouch;

export default og.game({
  states: shellStates,
  resources: kit.resources,
  systems: [Shell, ...kit.systems],
  start(world) { warmKitSfx(world); warmKitVfx(world); kit.start(world); startShell(world); },
  ui(world) { mountShell(world, () => kitHud.renderKitHud(world), touch ? () => touch(world) : undefined); },
  commands: { ...shellCommands, kit_new: world => sendShell(world, "new"), ...kit.commands },
  facts: kit.facts,
});
