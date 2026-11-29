import { og } from "@origingame/engine";
import { mount } from "@origingame/engine/ui";
import { LoadoutScreen } from "../assets/ui/loadout.tsx";
import { SemanticCatalogue } from "../assets/ui/catalogue.tsx";

export default og.game({
  tick: 60,
  start(world) {
    for (const name of ["touch-move", "touch-remap", "touch-look", "touch-pad", "touch-drag"]) {
      og.input.defineAction(world, { name, kind: "axis2" });
    }
    og.input.defineAction(world, { name: "touch-fire", kind: "button", holdMs: 50 });
  },
  ui(world) {
    mount(world, () => SemanticCatalogue({ children: LoadoutScreen }), {}, { layer: "modal" });
  },
});
