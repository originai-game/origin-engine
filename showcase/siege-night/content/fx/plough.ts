import { file } from "@origingame/engine/author";
import { billows } from "../../lib/effects.ts";

// What the shield throws up as he runs behind it.
export default file.vfx({
  duration: 0.6,
  elements: [
    { life: 0.42, offset: [0, 0.15, 0.6], rotate: [-35, 0, 0], node: billows({ rate: 46 }, { kind: "cone", angleDegrees: 28, radius: 0.5 }, [0.5, 1], { speed: [1.5, 4], alpha: 0.4, life: [0.5, 1.1] }) },
    { life: 0.42, offset: [0, 1, 0.8], node: { kind: "mesh", shape: { kind: "sphere" }, size: [1.7, 1.8, 0.7], effect: { look: { kind: "distortion", strength: 0.05 }, alpha: { kind: "curve", keys: [[0, 0], [0.2, 1], [1, 0]] } } } },
  ],
});
