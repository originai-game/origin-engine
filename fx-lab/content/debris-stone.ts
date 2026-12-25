import { file } from "@origingame/engine/author";

// A blow on stone: the hit holds, then the pieces fly, fall and settle.
export default file.vfx({ duration: 1.6, events: [{ time: 0.1, name: "impact" }], elements: [
  { at: "impact", life: 1.5, offset: [0, -1.6, 0], node: { kind: "debris", count: 28, size: [0.05, 0.28], speed: [3, 7.5], spread: 50, radius: 0.35, surface: { color: [0.34, 0.31, 0.28], roughness: 0.95 } } },
] });
