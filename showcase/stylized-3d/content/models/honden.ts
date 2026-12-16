import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/honden.glb",
  pivot: "bottom",
  height: 7.4,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
