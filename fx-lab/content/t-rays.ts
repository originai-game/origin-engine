import { file } from "@origingame/engine/author";
const e = { look: { kind: "emissive" }, color: [2.6, 0.7, 0.12, 1] } as const;
export default file.vfx({ duration: 0.6, elements: [
  { life: 0.6, offset: [-1.5, 1, 0], node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", length: [0.5, 1.4] }, effect: e } },
  { life: 0.6, offset: [1.5, 0.05, 0], node: { kind: "mesh", shape: { kind: "cracks", length: [0.8, 1.4] }, effect: e } },
  { life: 0.6, offset: [4, 0.6, 0], node: { kind: "mesh", shape: { kind: "spiral", turns: -1 }, effect: { ...e, doubleSided: true } } },
] });
