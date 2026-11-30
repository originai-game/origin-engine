import { file } from "@origingame/engine/author";

// The path's bridge: oak boards over a dressed-stone deck between ashlar
// parapets. Each material's maps come from `scripts/road-textures.ts`,
// drawn at `tile` metres across and along the road.
const maps = (stem: string) => ({
  map: `textures/${stem}.png`, normalMap: `textures/${stem}-n.png`,
  metalnessMap: `textures/${stem}-mr.png`, aoMap: `textures/${stem}-ao.png`, roughness: 1, stochastic: 1,
});
export default file.materials({ materials: [
  { name: "boards", labels: ["deck"], tile: [2, 2], surface: { ...maps("planks"), color: [1, 1, 1] } },
  { name: "ashlar", labels: ["parapet", "coping"], tile: [1.6, 1.6], surface: { ...maps("ashlar"), color: [0.6, 0.56, 0.5] } },
] });
