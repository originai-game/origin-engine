import { file } from "@origingame/engine/author";

// A plain weave, 32 threads across a repeat, pale so that a material's `color`
// dyes it. A garment's `tile` says how much cloth the repeat covers: 4 cm is
// a fine jersey, 7 cm coarse wool.
export default file.surface({
  pattern: "cloth", side: 512, size: { x: 0.04, y: 0.04 }, relief: 0.0005,
  color: { r: 0.8, g: 0.8, b: 0.8 }, weathering: 0.5, seed: 6,
});
