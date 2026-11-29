import { og } from "@origingame/engine";
import { mount } from "@origingame/engine/ui";
import { LoadoutScreen } from "../assets/ui/loadout.tsx";

export default og.game({
  tick: 60,
  ui(world) {
    mount(world, () => LoadoutScreen(), {}, { layer: "modal" });
  },
});
