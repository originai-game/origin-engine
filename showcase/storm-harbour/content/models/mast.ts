import { file } from "@origingame/engine/author";

// The Morning Star's mast and boom, cut out of her model: the break on y 0, the boom +z.
export default file.import({
  kind: "model",
  source: "assets/models/mast.glb",
  pivot: "origin",
  lods: [1, 0.4],
  provenance: { source: "origingame gateway: gpt-image-2.6-sunburst, hy-3d-3.6", licence: "generated" },
});
