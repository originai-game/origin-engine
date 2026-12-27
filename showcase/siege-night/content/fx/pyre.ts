import { file } from "@origingame/engine/author";
import { billows, char, flames, flicker, sparks } from "../../lib/effects.ts";

// Pitch alight, over a pool 3.2 m in radius: it takes from the middle out,
// stands taller than a man for eight seconds, and dies to embers.
export default file.vfx({
  duration: 8.6,
  events: [{ name: "caught", time: 0 }, { name: "dying", time: 7 }],
  elements: [
    { life: 0.35, offset: [0, 0.8, 0], node: { kind: "light", color: [1, 0.5, 0.16], distance: 16, intensity: { kind: "curve", keys: [[0, 0], [0.2, 190], [1, 60]] } } },
    { node: flames({ burst: 26 }, { kind: "ring", radius: 1.2 }, [2, 3.4], { speed: [2, 6], spread: 24, life: [0.5, 0.9] }) },
    { until: "dying", node: flames({ rate: 38 }, { kind: "ring", radius: 2.9 }, [1.5, 3], { speed: [0, 0.4], spread: 20 }) },
    { until: "dying", node: flames({ rate: 26 }, { kind: "ring", radius: 3.1 }, [0.6, 1.2], { speed: [0, 0.4], life: [0.35, 0.6] }) },
    { at: 0.3, until: "dying", offset: [0, 1.3, 0], node: flicker(75, 15) },
    { at: "dying", life: 1.6, offset: [0, 0.7, 0], node: { kind: "light", color: [1, 0.35, 0.08], distance: 12, intensity: { kind: "curve", keys: [[0, 75], [1, 0]] } } },
    { until: "dying", offset: [0, 0.8, 0], node: sparks({ rate: 34 }, { kind: "ring", radius: 2.6 }, [0.5, 2.5], { rise: 2.4, life: [1, 2.8], spread: 50 }) },
    { at: 0.5, until: "dying", offset: [0, 2.6, 0], node: billows({ rate: 5 }, { kind: "ring", radius: 1.6 }, [1.8, 2.8], { grey: [0.045, 0.04, 0.038], alpha: 0.4, life: [2.2, 3.8], speed: [0.2, 0.8], rise: 1, drag: 0.35, grow: 2.4 }) },
    { life: 8.6, node: char(7.4, 1.5) },
  ],
});
