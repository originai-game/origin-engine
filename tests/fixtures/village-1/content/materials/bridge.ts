import { file } from "@origingame/engine/author";

// The stone bridge over the stream, dirty where it meets the water and the lane.
export default file.materials({ materials: [
  { name: "bridge-stone", labels: ["stone", "break", "mortar"], tile: [1.6, 1.6], surface: { map: "textures/stone.jpg", normalMap: "textures/stone-normal.png", color: [0.36, 0.34, 0.29], roughness: 0.92, grime: 0.5, grimeHeight: 0.9, grimeColor: [0.05, 0.055, 0.03], stains: 0.5 } },
  { name: "bridge-deck", labels: ["deck"], tile: [1.6, 1.6], surface: { map: "textures/stone.jpg", normalMap: "textures/stone-normal.png", color: [0.33, 0.31, 0.26], roughness: 0.9, stains: 0.4 } },
] });
