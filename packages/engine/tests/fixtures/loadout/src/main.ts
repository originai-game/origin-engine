import { og } from "@origingame/engine";
import { mount } from "@origingame/engine/ui";
import { LoadoutScreen } from "../assets/ui/loadout.tsx";
import { SemanticCatalogue } from "../assets/ui/catalogue.tsx";

export default og.game({
  tick: 60,
  ui(world) {
    mount(world, () => SemanticCatalogue({ children: LoadoutScreen }), {}, { layer: "modal" });
  },
});
