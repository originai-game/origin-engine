import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/heroine.glb",
  pivot: "bottom",
  height: 1.65,
  relaxSkin: true,
  lods: [1, 0.5],
});
