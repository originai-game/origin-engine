import { file } from "@origingame/engine/author";

// Fired grey clay, for tiles that each have a tone of their own, 1 m across.
export default file.surface({ pattern: "concrete", side: 512, size: { x: 1, y: 1 }, relief: 0.003, color: { r: 0.105, g: 0.108, b: 0.112 }, weathering: 0.6, seed: 17 });
