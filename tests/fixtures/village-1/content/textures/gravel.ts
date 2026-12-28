import { file } from "@origingame/engine/author";

// The stream's bed and bars: rounded stones in grit, 3 m across.
export default file.surface({ pattern: "alluvium", side: 1024, size: { x: 3, y: 3 }, relief: 0.08, color: { r: 0.2, g: 0.19, b: 0.165 }, weathering: 0.3, seed: 9 });
