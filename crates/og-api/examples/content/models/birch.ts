import { file } from "@origingame/engine/author";

// A birch, the first to come up on open ground.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "birch", input: { kind: "plant", desc: { kind: "birch", seed: 4, stand: 5 } } },
] } });
