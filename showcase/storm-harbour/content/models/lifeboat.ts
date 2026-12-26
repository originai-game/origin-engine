import { file } from "@origingame/engine/author";

// The rescue boat, 14 m over all: its keel's lowest point on y 0, its bow +z.
export default file.import({
  kind: "model",
  source: "assets/models/lifeboat.glb",
  pivot: "bottom",
  height: 4.9217,
  streamTextures: true,
  lods: [1, 0.4, 0.12, 0.03],
  provenance: { source: "origingame gateway: gpt-image-2.6-sunburst, hy-3d-3.6", licence: "generated" },
});
