import { og } from "@origingame/engine";
import { Shell, shellStates, startShell, sendShell, shellCommands } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";

export default og.game({
  states: shellStates,
  systems: [Shell],
  start: startShell,
  ui: mountShell,
  commands: {
    ...shellCommands,
    kit_new: world => sendShell(world, "new"),
    kit_leave(world) {
      const flow = og.flow.current(world);
      if (flow === null) throw new Error("No film is playing");
      const chosen = og.flow.choose(world, flow, 1);
      if (!chosen.ok) throw new Error(chosen.reason);
    },
  },
  facts(world) {
    const flow = og.flow.current(world), view = flow === null ? null : og.flow.view(world, flow);
    return { flow: flow === null ? 0 : 1, left: view?.node === "leave" ? 1 : 0 };
  },
});
