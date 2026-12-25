import { file } from "@origingame/engine/author";

// The same pieces, stopped in the air by a hit stop, then slow, then at full speed.
export default file.vfx({ duration: 1.6, events: [{ time: 0.05, name: "impact" }], elements: [
  { at: "impact", life: 1.4, offset: [0, -1.6, 0], node: { kind: "debris", count: 28, size: [0.05, 0.28], speed: [3, 7.5], spread: 50, radius: 0.35, surface: { color: [0.34, 0.31, 0.28], roughness: 0.95 } } },
  { at: ["impact", 0.2], life: 0.25, node: { kind: "hit-stop" } },
  { at: ["impact", 0.2], life: 0.15, node: { kind: "slow-motion", pace: 0.2 } },
] });
