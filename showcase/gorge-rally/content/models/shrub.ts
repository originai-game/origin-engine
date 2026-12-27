import { file } from "@origingame/engine/author";

// A low bush for the open slopes.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "shrub", input: { kind: "plant", desc: { kind: "shrub", seed: 5 } } },
] } });
