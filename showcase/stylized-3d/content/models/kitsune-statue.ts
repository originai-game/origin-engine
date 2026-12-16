import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/kitsune-statue.glb",
  pivot: "bottom",
  height: 2.0,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
