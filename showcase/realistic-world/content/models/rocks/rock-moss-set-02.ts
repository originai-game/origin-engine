import { file } from "@origingame/engine/author";

// Poly Haven's rock_moss_set_02 (CC0, LICENSES.md), a photoscan reduced to a quarter
// of its triangles, with three coarser levels for distance.
export default file.import({
  kind: "model", streamTextures: true, source: "assets/models/rock_moss_set_02/rock_moss_set_02_1k.gltf",
  process: { decimate: { ratio: 0.25 } }, lods: [1, 0.35, 0.1, 0.01], collider: "convex",
});
