import { file } from "@origingame/engine/author";

// An old pine with a clear stem, grown in a stand.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "pine-old", input: { kind: "plant", desc: { kind: "pine", seed: 11, stand: 6, trunk: { length: 15, radius: 0.3 } } } },
] } });
