import { file } from "@origingame/engine/author";

// The island's conifer: a tall narrow cone of whorled boughs, as the upper
// valley sides carry it. Far copies draw as the cooked impostor.
export default file.model({ kind: "geometry", desc: {
  options: { impostor: true, lods: [1, 0.3, 0.1] },
  items: [{ name: "spruce", input: { kind: "plant", desc: {
    kind: "pine", seed: 11,
    trunk: { length: 17, radius: 0.32 },
    crown: { shape: "cone", density: 0.7 },
    leaves: { size: 0.45, color: [0.07, 0.15, 0.07], color2: [0.1, 0.19, 0.08], colorVariation: 0.25 },
    bark: { pattern: "plates", color: [0.32, 0.25, 0.2] },
  } } }],
} });
