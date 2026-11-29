import { file } from "@origingame/engine/author";

// A procedural tree grown from a seed: trunk, branches and needles.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "pine", input: { kind: "plant", desc: {
    kind: "pine", seed: 3,
    trunk: { length: 6, radius: 0.25 },
    leaves: { size: 0.4, color: [0.15, 0.3, 0.12] },
  } } },
] } });
