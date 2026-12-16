import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/chevron-sign.glb",
  pivot: "bottom",
  height: 2.05,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
