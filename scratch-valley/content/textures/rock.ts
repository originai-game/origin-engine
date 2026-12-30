import { file } from "@origingame/engine/author";

// Weathered grey rock, 5 m across.
export default file.surface({
  pattern: "stone", side: 2048, size: { x: 5, y: 5 }, relief: 0.12,
  color: { r: 0.2, g: 0.19, b: 0.17 }, weathering: 0.6, seed: 12,
});
