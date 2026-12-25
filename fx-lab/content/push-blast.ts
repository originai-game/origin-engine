import { file } from "@origingame/engine/author";

// A blast pushes for a tenth of a second and leaves the rest to physics.
export default file.vfx({ duration: 1.6, events: [{ time: 0.2, name: "impact" }], elements: [
  { at: "impact", life: 0.1, offset: [0, -1.6, 0], node: { kind: "force", strength: 35, radius: 2.5 } },
  { at: "impact", life: 0.5, offset: [0, -1.5, 0], node: { kind: "wind", strength: 14, radius: { kind: "curve", keys: [[0, 0.5], [1, 9]] }, band: 2 } },
] });
