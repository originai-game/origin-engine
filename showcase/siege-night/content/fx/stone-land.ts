import { file } from "@origingame/engine/author";
import { billows, char, curve, flames, sparks } from "../../lib/effects.ts";

// A burning stone comes down on the field: earth thrown up in a crown, fire
// that runs out along the ground from under it, and a dark place after.
export default file.vfx({
  duration: 7,
  events: [{ name: "impact", time: 0 }],
  elements: [
    { node: { kind: "shake", trauma: 0.42 } },
    { life: 0.55, offset: [0, 1.4, 0], node: { kind: "light", color: [1, 0.48, 0.16], distance: 26, intensity: curve([0, 300], [0.15, 170], [1, 0]) } },
    { life: 0.5, node: { kind: "solid", shape: { kind: "spikes", count: 19, spread: 360, height: [0.8, 3.1], radius: [0.7, 2], width: [0.3, 0.7], lean: [12, 48], seed: 11 }, scale: curve([0, 0.2], [0.14, 1.1], [1, 0.95]), fade: 0.3, surface: { color: [0.055, 0.042, 0.032], roughness: 1 } } },
    { node: flames({ burst: 30 }, { kind: "ring", radius: 1.6 }, [2.2, 4.2], { speed: [3, 9], spread: 34, life: [0.45, 0.9], heat: 1.15 }) },
    { at: 0.25, life: 2.6, node: flames({ rate: 24 }, { kind: "ring", radius: 2.4 }, [0.7, 1.6], { speed: [0, 0.4] }) },
    { offset: [0, 0.3, 0], node: billows({ burst: 26 }, { kind: "ring", radius: 1.4 }, [1.5, 2.8], { grey: [0.2, 0.17, 0.14], speed: [4, 11], spread: 30, alpha: 0.5, life: [1.3, 3] }) },
    { at: 0.08, offset: [0, 1.4, 0], node: billows({ burst: 12 }, { kind: "sphere", radius: 1 }, [2, 3.2], { grey: [0.06, 0.052, 0.046], speed: [1, 4], alpha: 0.55, life: [2.2, 4], rise: 0.8 }) },
    { offset: [0, 0.5, 0], node: sparks({ burst: 120 }, { kind: "cone", angleDegrees: 62, radius: 0.8 }, [5, 18], { life: [0.5, 1.8] }) },
    { life: 4, node: { kind: "debris", count: 60, size: [0.08, 0.42], speed: [5, 13], spread: 52, radius: 1, surface: { color: [0.065, 0.05, 0.04], roughness: 1 } } },
    { life: 7, node: char(8, 2) },
  ],
});
