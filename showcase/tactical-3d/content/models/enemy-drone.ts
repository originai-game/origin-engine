import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/enemy-drone.glb",
  pivot: "bottom",
  height: 0.68,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
