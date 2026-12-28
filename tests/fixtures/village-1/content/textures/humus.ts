import { file } from "@origingame/engine/author";

// The wood's floor: leaves and earth, 2 m across.
export default file.surface({ pattern: "soil", side: 1024, size: { x: 2, y: 2 }, relief: 0.025, color: { r: 0.085, g: 0.056, b: 0.032 }, moisture: 0.2, weathering: 0.3, seed: 5 });
