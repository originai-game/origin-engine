import { file } from "@origingame/engine/author";

// Trodden yard earth, 2.2 m across.
export default file.surface({ pattern: "soil", side: 1024, size: { x: 2.2, y: 2.2 }, relief: 0.012, color: { r: 0.215, g: 0.155, b: 0.095 }, moisture: 0.02, weathering: 0.6, seed: 14 });
