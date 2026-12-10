import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/torii.glb",
  pivot: "bottom",
  height: 5.4,
  lods: [1, 0.5, 0.2],
});
