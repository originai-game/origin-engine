import { file } from "@origingame/engine/author";

// A young pine, boughs down to the ground.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "pine-young", input: { kind: "plant", desc: { kind: "pine", seed: 41, trunk: { length: 6, radius: 0.12 } } } },
] } });
