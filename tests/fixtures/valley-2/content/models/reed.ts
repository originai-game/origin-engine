import { file } from "@origingame/engine/author";

// Reeds in the slack water.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "reed", input: { kind: "plant", desc: { kind: "reed", seed: 9 } } },
] } });
