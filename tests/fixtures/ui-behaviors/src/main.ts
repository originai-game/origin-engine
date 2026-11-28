import { og } from "@origingame/engine";
import { mount } from "@origingame/engine/ui";
import { Demo } from "./ui/loadout.tsx";

export default og.game({
  start() {},
  facts: (world) => {
    const scope = og.ui.scope(world, "demo");
    return scope.get(scope.writable("picked", { value: "sword", source: "" }));
  },
  ui(world) {
    const picked = og.ui.scope(world, "demo").writable("picked", { value: "sword", source: "" });
    mount(world, Demo, { picked }, { layer: "menu" });
  },
});
