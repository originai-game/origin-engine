import { file } from "@origingame/engine/author";

// The grove's broadleaf, an oak among the pines.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "island-oak", input: { kind: "plant", desc: {
  kind: "oak", seed: 5, crown: { density: 0.96 },
  branch1: { length: 4.1, angle: 60 }, branch2: { length: 2.15 },
  leaves: { width: 0.8, sizeVariance: 0.24, color: [0.065, 0.115, 0.04], color2: [0.125, 0.19, 0.065] },
} } }] } });
