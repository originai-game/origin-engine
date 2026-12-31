import { file } from "@origingame/engine/author";

// The floor of a wood: crumbled leaves and earth, damp, 2 m across.
export default file.surface({
  pattern: "soil", side: 1024, size: { x: 2, y: 2 }, relief: 0.025,
  color: { r: 0.075, g: 0.05, b: 0.03 }, moisture: 0.25, weathering: 0.3, seed: 5,
});
