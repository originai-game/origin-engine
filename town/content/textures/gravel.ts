import { file } from "@origingame/engine/author";

// River gravel: round stones in grit, 3 m across.
export default file.surface({
  pattern: "alluvium", side: 1024, size: { x: 3, y: 3 }, relief: 0.06,
  color: { r: 0.22, g: 0.205, b: 0.18 }, weathering: 0.3, seed: 9,
});
