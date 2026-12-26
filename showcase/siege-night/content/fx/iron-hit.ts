import { file } from "@origingame/engine/author";
import { curve, sparks } from "../../lib/effects.ts";

// Something struck the Bellbreaker's iron.
export default file.vfx({
  duration: 0.8,
  elements: [
    { life: 0.16, node: { kind: "light", color: [1, 0.6, 0.25], distance: 7, intensity: curve([0, 34], [1, 0]) } },
    { node: sparks({ burst: 30 }, { kind: "sphere", radius: 0.18 }, [3, 11], { spread: 180, life: [0.2, 0.75] }) },
  ],
});
