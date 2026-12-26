import { file } from "@origingame/engine/author";

// One layer the cook draws, 12 drawings at 20 a second: a ring that tears as it opens. A
// drawing of the game's own is several, from back to front.
export default file.vfx2d({
  recipe: {
    w: 96, h: 80, frames: 12, fps: 20, seed: 3,
    ramps: { main: "dust" },
    layers: [{ type: "ring", ramp: "$main", r0: 0.25, r1: 0.95, th: 0.16, thEnd: 0.02, breakup: 0.6 }],
  },
});
