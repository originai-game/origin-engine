import { file } from "@origingame/engine/author";
import { billows, curve, sparks } from "../../lib/effects.ts";

// A stone meets the wall, whose face looks to -Z: lime dust bursts out of the
// joints and pours down it, and chips rain off. The blocks are og.destruction's.
export default file.vfx({
  duration: 6,
  events: [{ name: "impact", time: 0 }],
  elements: [
    { node: { kind: "shake", trauma: 0.45 } },
    { life: 0.25, offset: [0, 0, -1.5], node: { kind: "light", color: [1, 0.6, 0.3], distance: 18, intensity: curve([0, 150], [1, 0]) } },
    { rotate: [-90, 0, 0], node: billows({ burst: 30 }, { kind: "cone", angleDegrees: 58, radius: 1.3 }, [1.3, 2.6], { speed: [4, 12], spread: 20, alpha: 0.62, life: [1.4, 3.2] }) },
    { at: 0.1, life: 1.1, offset: [0, 0.6, -1], node: billows({ rate: 22 }, { kind: "box", halfExtents: [2.4, 0.8, 0.3] }, [1.4, 2.2], { speed: [0, 0.6], alpha: 0.42, life: [2, 3.6], rise: -1.6, drag: 0.7 }) },
    { life: 4, rotate: [-90, 0, 0], node: { kind: "debris", count: 110, size: [0.05, 0.42], speed: [3, 13], spread: 72, radius: 1.6, surface: { color: [0.3, 0.28, 0.25], roughness: 0.95 } } },
    { rotate: [-90, 0, 0], node: sparks({ burst: 60 }, { kind: "cone", angleDegrees: 70, radius: 0.6 }, [4, 14]) },
  ],
});
