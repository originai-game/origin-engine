import { og } from "@origingame/engine";
import { Shell, shellStates, startShell, sendShell, shellCommands } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { warmKitVfx } from "./kit-support.ts";
import { KIT_SFX } from "./kit-sfx.ts";
import { kit } from "./kit.ts";
import { cauldron } from "./cauldron.ts";
import { kitHud } from "./kit-hud.tsx";
import { Puppets, startPuppets } from "./puppets.ts";
import { mountPanels } from "./panels.tsx";
import { rpgHud } from "./hud-state.ts";

const touch = kitHud.touch;

export default og.game({
  states: shellStates,
  resources: [...kit.resources, ...cauldron.resources],
  systems: [Shell, ...kit.systems, ...cauldron.systems, Puppets],
  start(world) { const village = og.stream.request(world, "village"); if (!village.ok) throw new Error(village.reason); og.audio.defineCues(world, KIT_SFX); warmKitVfx(world); kit.start(world); cauldron.start(world); startPuppets(world); startShell(world); },
  ui(world) {
    const hud = rpgHud(world);
    mountShell(world, hud, () => kitHud.render(world), touch ? () => touch(world) : undefined);
    mountPanels(world, hud);
  },
  commands: {
    ...shellCommands, kit_new: world => sendShell(world, "new"), ...kit.commands, ...cauldron.commands,
    // A capture's screen set up in one tick (the world at tick 0 is the fresh
    // start): play at once, then the satchel, Sable's stall, the healer's
    // words or the pause menu.
    play: (world, args) => {
      sendShell(world, "resume");
      const what = args[0] ?? "";
      if (what === "bag" || what === "shop" || what === "dialogue") kit.commands.rpg_open(world, [what]);
      if (what === "pause") sendShell(world, "pause");
    },
  },
  facts: (world) => ({ ...kit.facts(world), ...cauldron.facts(world) }),
});
