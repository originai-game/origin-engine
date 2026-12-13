import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/gt-roadster.glb",
  pivot: "bottom",
  front: "+z",
  height: 1.245,
  lods: [1, 0.5, 0.2],
});
