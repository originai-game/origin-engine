import { file } from "@origingame/engine/author";

// A looping warm glow: the og.Vfx drawn in front of the backdrop and the tiles.
export default file.vfx({
  duration: 1,
  looping: true,
  elements: [
    { at: 0, life: 1, offset: [0, 0, 0], rotate: [0, 0, 0], velocity: [0, 0, 0], acceleration: [0, 0, 0], node: { kind: "glow", color: [3, 1.6, 0.5, 1], size: 6 } },
  ],
});
