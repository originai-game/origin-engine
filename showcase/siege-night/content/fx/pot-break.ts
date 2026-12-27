import { file } from "@origingame/engine/author";
import { billows } from "../../lib/effects.ts";

// The pot bursts: its shards, and the pitch thrown up in a crown that falls in gobs.
export default file.vfx({
  duration: 1.4,
  elements: [
    { life: 1.4, node: { kind: "debris", count: 16, size: [0.05, 0.16], speed: [2, 5.5], spread: 70, surface: { color: [0.33, 0.17, 0.09], roughness: 0.9 } } },
    { life: 1.1, node: { kind: "debris", count: 60, shape: { kind: "sphere" }, proportions: [1, 0.7, 1.5], size: [0.04, 0.17], speed: [2.5, 7], spread: 62, bounce: 0, radius: 0.6, surface: { color: [0.008, 0.006, 0.005], roughness: 0.1 } } },
    { life: 0.32, node: { kind: "solid", shape: { kind: "spikes", count: 15, spread: 360, height: [0.3, 1.1], radius: [0.35, 1.1], width: [0.1, 0.24], lean: [25, 60], seed: 3 }, scale: { kind: "curve", keys: [[0, 0.3], [0.35, 1.25], [1, 1.5]] }, fade: 0.2, surface: { color: [0.008, 0.006, 0.005], roughness: 0.1 } } },
    { node: billows({ burst: 6 }, { kind: "ring", radius: 0.8 }, [0.7, 1.2], { grey: [0.12, 0.1, 0.08], alpha: 0.25, life: [0.6, 1.1] }) },
  ],
});
