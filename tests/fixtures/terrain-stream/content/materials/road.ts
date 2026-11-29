import { file } from "@origingame/engine/author";

// The path's bridge: an oak deck between stone kerbs.
export default file.materials({ materials: [
  { name: "deck", labels: ["deck"], tile: [2, 2], surface: { color: [0.34, 0.24, 0.15], roughness: 0.8 } },
  { name: "kerb", labels: ["kerb"], tile: [1, 1], surface: { color: [0.5, 0.49, 0.46], roughness: 0.9 } },
] });
