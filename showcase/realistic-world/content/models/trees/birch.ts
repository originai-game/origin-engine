import { file } from "@origingame/engine/author";

// Birches at the wood's edge and along the rivers: pale peeling bark and a
// narrow light crown.
export default file.model({ kind: "geometry", desc: {
  options: { impostor: true, lods: [1, 0.3, 0.1] },
  items: [{ name: "birch", input: { kind: "plant", desc: {
    kind: "birch", seed: 5,
    trunk: { length: 11, radius: 0.18 },
    leaves: { color: [0.2, 0.33, 0.09], color2: [0.27, 0.38, 0.1], colorVariation: 0.3 },
  } } }],
} });
