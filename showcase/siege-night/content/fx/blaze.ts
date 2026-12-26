import { file } from "@origingame/engine/author";
import { billows, flames, sparks } from "../../lib/effects.ts";

// A fire that burns all night: a brazier, a brand, a breach. One metre across at scale 1; its light is the game's.
export default file.vfx({
  duration: 4, looping: true,
  elements: [
    { node: flames({ rate: 13, prewarm: true }, { kind: "sphere", radius: 0.22 }, [1, 1.9], { spread: 10 }) },
    { node: flames({ rate: 9, prewarm: true }, { kind: "sphere", radius: 0.34 }, [0.5, 1], { life: [0.35, 0.6] }) },
    { offset: [0, 0.5, 0], node: sparks({ rate: 7, prewarm: true }, { kind: "sphere", radius: 0.25 }, [0.8, 2.4], { rise: 1.6, life: [0.8, 2.2], spread: 25 }) },
    { offset: [0, 1.5, 0], node: billows({ rate: 2.2, prewarm: true }, { kind: "sphere", radius: 0.2 }, [0.7, 1.1], { grey: [0.06, 0.055, 0.05], alpha: 0.32, life: [2, 3.4], speed: [0.7, 1.3], spread: 12, rise: 0.5, drag: 0.3, grow: 2.6 }) },
  ],
});
