import { file } from "@origingame/engine/author";

// A blow drawn by the cook, 12 drawings at 20 a second: a star that hollows out, a ragged
// ring, chips and a last puff. `main` recolours all of it.
export default file.vfx2d({
  recipe: {
    w: 96, h: 80, frames: 12, fps: 20, seed: 3, outline: "outside", outlineColor: "#2a1020",
    ramps: { main: "fire", smoke: "dust", spark: "fire" },
    layers: [
      { type: "puffs", ramp: "$smoke", t0: 0.25, count: 7, r0: 0.16, r1: 0.3, spread: 0.45, rise: 0.25, life: [0.5, 0.8], emit: 0.1 },
      { type: "ring", ramp: "$main", t1: 0.7, r0: 0.25, r1: 0.95, th: 0.16, thEnd: 0.02, breakup: 0.6 },
      { type: "star", ramp: "$main", t1: 0.55, points: 7, r: 1.05, inner: 0.28, jitter: 0.55, sharp: 1.15, pop: 0.2, hollow: 0.9, gain: 1.3 },
      { type: "particles", ramp: "$spark", mode: "burst", shape: "streak", count: 9, size: 2, speed: [2, 3.2], drag: 3, life: [0.35, 0.7], heat: [1, 0.55] },
    ],
  },
});
