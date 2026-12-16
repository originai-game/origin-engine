import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/searchlight-mast.glb",
  pivot: "bottom",
  height: 4.8,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
