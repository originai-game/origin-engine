import { file } from "@origingame/engine/author";

// A pine of the island's grove, grown by the engine's plant generator.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "island-pine-a", input: { kind: "plant", desc: { kind: "pine", seed: 3, leaves: { count: 24, size: 0.68, color: [0.115, 0.205, 0.09] } } } }] } });
