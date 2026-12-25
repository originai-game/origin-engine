import { file, ref } from "@origingame/engine/author";

// A body of light: the model goes, its rim and the lines across it stay.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, node: { kind: "body", whole: true, look: { kind: "emissive", opacity: 0.15 }, dissolve: { amount: { kind: "curve", keys: [[0, 0], [0.12, 1], [1, 1]] }, grain: 0.03, edge: [0.6, 2.4, 4, 1], edgeWidth: 0.1 },
    effect: { color: [0.16, 0.75, 1.3, 1], fresnel: { power: 1.3, strength: 0.75 }, shader: ref("base/holo-lines"), alpha: { kind: "curve", keys: [[0, 0], [0.12, 1], [0.9, 1], [1, 0]] } } } },
  { life: 1.6, offset: [0, 1, 0], node: { kind: "light", color: [0.3, 0.75, 1], distance: 3, intensity: { kind: "curve", keys: [[0, 0], [0.12, 3], [0.9, 3], [1, 0]] } } },
] });
