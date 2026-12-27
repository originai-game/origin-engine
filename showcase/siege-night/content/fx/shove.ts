import { file } from "@origingame/engine/author";
import { billows, curve } from "../../lib/effects.ts";

// The shield driven home, ahead of him (+Z): the air it moves bends the picture,
// and the dirt under their feet goes with them. `weight` (0 to 1) is what he gives back.
export default file.vfx({
  duration: 1.1,
  params: [{ name: "weight", default: 0.2 }],
  elements: [
    { life: 0.26, offset: [0, 0.95, 0.9], velocity: [0, 0, 11], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.35, band: 0.7, height: [-0.5, 0] } }, size: [1.1, 0.8, 1], scale: curve([0, 0.5], [1, 1.9]),
      effect: { look: { kind: "distortion", strength: 0.07 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
    { offset: [0, 0.15, 1], rotate: [78, 0, 0], node: billows({ burst: 9 }, { kind: "cone", angleDegrees: 30, radius: 0.5 }, [0.6, 1.1], { speed: [4, 9], spread: 14, alpha: 0.42, life: [0.6, 1.2], drag: 3 }) },
    { life: 1, offset: [0, 0.1, 1.1], rotate: [62, 0, 0], node: { kind: "debris", count: 18, size: [0.02, 0.08], speed: [3, 8], spread: 36, radius: 0.6, surface: { color: [0.09, 0.07, 0.05], roughness: 1 } } },
    { when: "weight", amount: "weight", life: 0.5, offset: [0, 0.12, 1.5], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.6, band: 0.8, start: 205, length: 130, colors: [[1, 1, 1, 0], [1, 1, 1, 0.9], [1, 1, 1, 0]] } }, scale: curve([0, 1], [0.4, 6.5], [1, 9]),
      effect: { look: { kind: "medium" }, doubleSided: true, color: [0.5, 0.44, 0.36, 0.8], alpha: curve([0, 1], [1, 0]), erosion: curve([0, 0.15], [1, 0.8]), erosionSoftness: 0.4, noise: { uv: { tile: [6, 1] } } } } },
  ],
});
