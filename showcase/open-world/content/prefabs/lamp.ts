import { file, ref } from "@origingame/engine/author";
import { LAMP_INTENSITY } from "../../lib/lamp.ts";

// A coastal street lantern post: its model, and a warm light inside/below the
// hanging cage (at y = 2.95 m, z = +0.62 m inward over the road) that lights
// the village lane and cottages at dusk without overexposing the cobbles.
export default file.prefab({
  entity: {
    name: "lamp",
    model: ref("base/models/lamp"),
    children: [{
      name: "light",
      components: {
        "og.Transform": { position: [0, 2.95, 0.62] },
        "og.PointLight": { color: [1, 0.78, 0.48], intensity: LAMP_INTENSITY * 0.72, distance: 24, radius: 0.25 },
      },
    }],
  },
});
