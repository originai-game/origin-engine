import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/tactical-rifle.glb",
  height: 0.36,
  streamTextures: true,
  lods: [1, 0.4, 0.15],
});
