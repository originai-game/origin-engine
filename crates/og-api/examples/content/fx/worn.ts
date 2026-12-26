import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// One shape's life: `scale` throws it past its size and lets it settle, then `erosion` eats it
// away in the grain of `noise`, stretched along it. Any shape and look take the same.
export default file.vfx({
  duration: 0.8,
  elements: [
    { life: 0.8, offset: [0, 1, 0], node: { kind: "mesh", shape: { kind: "spiral", turns: 0.4, width: 0.5, tilt: 90 },
      scale: curve([0, 0.2], [0.06, 1.08], [0.15, 1], [1, 1]),
      effect: { doubleSided: true, erosion: curve([0, 0], [0.2, 0.3], [1, 1]), erosionSoftness: 0.2, noise: { uv: { tile: [1, 4] } } } } },
  ],
});
