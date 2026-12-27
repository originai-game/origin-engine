import { file } from "@origingame/engine/author";
import { billows, flames, flicker, sparks } from "../../lib/effects.ts";

const wrapped = flames({ rate: 26, prewarm: true }, { kind: "sphere", radius: 0.42 }, [1.3, 2.1], { speed: [0, 0.3], spread: 180, life: [0.3, 0.55], rise: 0.4 });

// A stone wrapped in burning pitch, in flight: the fire that is on it goes
// with it, the rest streams out behind.
export default file.vfx({
  duration: 3, looping: true,
  elements: [
    { life: 3, node: flicker(70, 20) },
    { node: { ...wrapped, asset: { ...wrapped.asset, space: "local", wind: 0 } } },
    { node: flames({ rate: 40 }, { kind: "sphere", radius: 0.45 }, [0.9, 1.8], { speed: [0, 0.6], spread: 180, life: [0.3, 0.6], rise: 0.6 }) },
    { node: sparks({ rate: 46 }, { kind: "sphere", radius: 0.5 }, [0.5, 3], { spread: 180, life: [0.5, 1.6] }) },
    { node: billows({ rate: 20 }, { kind: "sphere", radius: 0.3 }, [0.9, 1.4], { grey: [0.05, 0.045, 0.04], alpha: 0.36, speed: [0, 0.5], life: [1.1, 2.1], rise: 0.4, grow: 2.4 }) },
  ],
});
