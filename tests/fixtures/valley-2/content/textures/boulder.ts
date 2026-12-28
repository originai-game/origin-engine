import { file } from "@origingame/engine/author";

// The skin of a river boulder: close-grained granite, 1.6 m across.
export default file.surface({ pattern: "granite", side: 1024, size: { x: 1.6, y: 1.6 }, grain: 0.004, relief: 0.012, color: { r: 0.25, g: 0.24, b: 0.225 }, weathering: 0.7, seed: 8 });
