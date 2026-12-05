import { file } from "@origingame/engine/author";

// Meadow flowers.
export default file.model({ kind: "geometry", desc: {
  items: [{ name: "daisy", input: { kind: "plant", desc: { kind: "daisy", seed: 2 } } }],
} });
