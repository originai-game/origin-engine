import { file } from "@origingame/engine/author";

// A second pine of the grove: another seed's boughs.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "island-pine-b", input: { kind: "plant", desc: {
  kind: "pine", seed: 11, branch1: { angle: 94, length: 3.8 },
  leaves: { count: 24, size: 0.7, width: 0.95, color: [0.055, 0.105, 0.06], color2: [0.095, 0.17, 0.085] },
} } }] } });
