import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/chozuya.glb",
  pivot: "bottom",
  height: 3.1,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
