import { file } from "@origingame/engine/author";

// Poly Haven's namaqualand_boulder_02 (CC0, LICENSES.md), a photoscan reduced to a quarter
// of its triangles, with three coarser levels for distance.
export default file.import({
  kind: "model", streamTextures: true, source: "assets/models/namaqualand_boulder_02/namaqualand_boulder_02_1k.gltf",
  process: { decimate: { ratio: 0.25 } }, lods: [1, 0.35, 0.1, 0.01], collider: "convex",
});
