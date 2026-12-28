import { file } from "@origingame/engine/author";

// Turf: short grass over dark soil, 2 m across.
export default file.surface({ pattern: "moss", side: 1024, size: { x: 2, y: 2 }, relief: 0.03, color: { r: 0.07, g: 0.095, b: 0.03 }, moisture: 0.1, seed: 3 });
