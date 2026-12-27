import { file } from "@origingame/engine/author";
import { billows, curve } from "../../lib/effects.ts";

// A bay goes in: dust shoots out at the foot on both sides, then stands over the gap.
export default file.vfx({
  duration: 8,
  elements: [
    { node: { kind: "shake", trauma: 0.7 } },
    ...[-90, 90].map((side) => ({ offset: [0, 0.5, side < 0 ? -1.4 : 1.4] as [number, number, number], rotate: [side * 0.92, 0, 0] as [number, number, number], node: billows({ burst: 34 }, { kind: "cone", angleDegrees: 50, radius: 2.4 }, [2, 3.8], { speed: [6, 15], spread: 26, alpha: 0.6, life: [2.4, 5], drag: 1.9 }) })),
    { at: 0.12, life: 1.2, offset: [0, 3.4, 0], node: billows({ rate: 34 }, { kind: "box", halfExtents: [3, 2.6, 0.8] }, [2.2, 3.6], { speed: [0.2, 1.4], alpha: 0.5, life: [2.8, 5], rise: -0.5, drag: 0.8 }) },
    { life: 5, offset: [0, 3, 0], node: { kind: "debris", count: 160, size: [0.06, 0.5], speed: [2, 9], spread: 180, radius: 2.8, surface: { color: [0.3, 0.28, 0.25], roughness: 0.95 } } },
    { life: 0.5, offset: [0, 0.4, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.7 } }, scale: curve([0, 1], [1, 16]), effect: { look: { kind: "distortion", strength: 0.05 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
  ],
});
