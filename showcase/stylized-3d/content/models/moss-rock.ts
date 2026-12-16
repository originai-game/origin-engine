import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/moss-rock.glb",
  pivot: "bottom",
  height: 1.8,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
});
