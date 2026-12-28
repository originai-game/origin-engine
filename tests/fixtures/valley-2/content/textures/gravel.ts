import { file } from "@origingame/engine/author";

// River gravel: round stones in grit, 3 m across.
export default file.surface({ pattern: "alluvium", side: 2048, size: { x: 3, y: 3 }, relief: 0.07, color: { r: 0.23, g: 0.215, b: 0.19 }, weathering: 0.3, seed: 9 });
