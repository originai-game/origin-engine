import { file } from "@origingame/engine/author";

// A pine of the island's grove, grown by the engine's plant generator.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "island-pine-a", input: { kind: "plant", desc: {
  kind: "pine", seed: 3, branch1: { angle: 88 },
  leaves: { count: 24, size: 0.72, width: 0.95, color: [0.075, 0.13, 0.055], color2: [0.13, 0.195, 0.085] },
} } }] } });
