import { file } from "@origingame/engine/author";

// The Morning Star, 16 m over all: her keel's lowest point on y 0, her bow +z. Her mast is cut off: the container (container.ts) stands there.
export default file.import({
  kind: "model",
  source: "assets/models/trawler.glb",
  pivot: "bottom",
  height: 7.0012,
  streamTextures: true,
  lods: [1, 0.4, 0.12, 0.03],
  provenance: { source: "origingame gateway: gpt-image-2.6-sunburst, hy-3d-3.6", licence: "generated" },
});
