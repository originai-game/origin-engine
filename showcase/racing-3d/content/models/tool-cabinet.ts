import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/tool-cabinet.glb",
  pivot: "bottom",
  height: 1.25,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
