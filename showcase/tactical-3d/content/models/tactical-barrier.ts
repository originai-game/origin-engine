import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/tactical-barrier.glb",
  pivot: "bottom",
  height: 1.05,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
