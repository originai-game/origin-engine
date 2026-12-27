import { file } from "@origingame/engine/author";
import { billows } from "../../lib/effects.ts";

// A block works loose, or a great foot comes down.
export default file.vfx({
  duration: 1.6,
  elements: [
    { node: billows({ burst: 6 }, { kind: "ring", radius: 0.5 }, [0.7, 1.4], { speed: [1, 3.4], alpha: 0.36, life: [0.8, 1.7] }) },
  ],
});
