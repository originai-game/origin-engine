import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/rally-car.glb",
  pivot: "bottom",
  front: "-x",
  height: 1.48,
  lods: [1, 0.5, 0.2],
});
