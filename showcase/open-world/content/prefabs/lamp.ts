import { file, ref } from "@origingame/engine/author";
import { LAMP_INTENSITY } from "../../lib/lamp.ts";

// A street lamp: its model, and a warm light under the head that lights
// the road at dusk.
export default file.prefab({
  entity: {
    name: "lamp",
    model: ref("base/models/lamp"),
    children: [{
      name: "light",
      components: {
        "og.Transform": { position: [0, 4.1, 0] },
        "og.PointLight": { color: [1, 0.78, 0.5], intensity: LAMP_INTENSITY, distance: 16, radius: 0.15 },
      },
    }],
  },
});
