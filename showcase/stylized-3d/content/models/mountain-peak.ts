import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/mountain-peak.glb",
  pivot: "bottom",
  height: 28,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
