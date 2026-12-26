import { file } from "@origingame/engine/author";
import { billows, flames, flicker, sparks } from "../../lib/effects.ts";

// Three metres of the pitch ditch, alight (along X): the fire leaps up as it
// arrives, stands three men tall for as long as the pitch lasts, and sinks.
export default file.vfx({
  duration: 9.5,
  events: [{ name: "stands", time: 0.3 }, { name: "sinks", time: 7.5 }],
  params: [{ name: "lit", default: 1 }],
  elements: [
    { node: flames({ burst: 16 }, { kind: "box", halfExtents: [1.5, 0.1, 0.6] }, [4, 7.5], { speed: [3, 8], life: [0.5, 1], heat: 1.2 }) },
    { until: "sinks", node: flames({ rate: 22 }, { kind: "box", halfExtents: [1.7, 0.1, 0.7] }, [3.4, 6.4], { life: [0.6, 1.05] }) },
    { until: "sinks", node: flames({ rate: 16 }, { kind: "box", halfExtents: [1.7, 0.1, 0.9] }, [1.2, 2.4], { life: [0.4, 0.7] }) },
    { at: "sinks", life: 1.4, node: flames({ rate: 13 }, { kind: "box", halfExtents: [1.7, 0.1, 0.7] }, [0.8, 1.7]) },
    { when: "lit", until: "sinks", offset: [0, 2.4, 0], node: flicker(230, 30) },
    { until: "sinks", offset: [0, 2.5, 0], node: sparks({ rate: 20 }, { kind: "box", halfExtents: [1.6, 0.8, 0.5] }, [1.5, 4.5], { rise: 3, life: [1.2, 3], spread: 30, size: [0.025, 0.075] }) },
    { at: 0.5, until: "sinks", offset: [0, 5.5, 0], node: billows({ rate: 2.6 }, { kind: "box", halfExtents: [1.4, 0.5, 0.5] }, [2.6, 4], { grey: [0.04, 0.036, 0.034], alpha: 0.42, speed: [1, 2.2], spread: 14, life: [2.6, 4.4], rise: 1.4, drag: 0.3, grow: 2.2 }) },
  ],
});
