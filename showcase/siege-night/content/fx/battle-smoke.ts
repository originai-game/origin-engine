import { file } from "@origingame/engine/author";
import { billows } from "../../lib/effects.ts";

// Smoke that stands over the field from something still burning, leaning with the wind.
export default file.vfx({
  duration: 8, looping: true,
  elements: [
    { offset: [0, 1.2, 0], node: billows({ rate: 2.6, prewarm: true }, { kind: "sphere", radius: 0.7 }, [2, 3.2], { grey: [0.07, 0.062, 0.058], alpha: 0.34, life: [7, 10], speed: [0.6, 1.1], spread: 18, rise: 0.12, drag: 0.08, grow: 3 }) },
  ],
});
