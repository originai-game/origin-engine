import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/sakura-hero.glb",
  pivot: "bottom",
  height: 6.8,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
