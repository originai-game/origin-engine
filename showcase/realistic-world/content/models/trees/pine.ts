import { file } from "@origingame/engine/author";

// A second conifer, shorter and broader, so a stand is never one tree.
export default file.model({ kind: "geometry", desc: {
  options: { impostor: true, lods: [1, 0.3, 0.1] },
  items: [{ name: "pine", input: { kind: "plant", desc: {
    kind: "pine", seed: 29,
    trunk: { length: 12, radius: 0.28 },
    crown: { shape: "ellipsoid", density: 0.6 },
    leaves: { size: 0.42, color: [0.09, 0.17, 0.07], color2: [0.12, 0.21, 0.09], colorVariation: 0.25 },
    bark: { pattern: "plates", color: [0.36, 0.27, 0.2] },
  } } }],
} });
