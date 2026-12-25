import { file } from "@origingame/engine/author";

// A hit throws up a column, then a shock wave runs out over the water.
export default file.vfx({ duration: 1.6, events: [{ time: 0.2, name: "impact" }], elements: [
  { at: "impact", life: 0.12, node: { kind: "water", strength: 1.6, radius: 1, splash: 1 } },
  { at: "impact", life: 0.6, node: { kind: "water", footprint: "ring", band: 0.7, strength: { kind: "curve", keys: [[0, 0.8], [1, 0]] }, radius: { kind: "curve", keys: [[0, 1], [1, 6]] }, splash: 0.4 } },
] });
