import { file, ref } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/characters/fisher.glb",
  relaxSkin: true,
  lods: [1, 0.4, 0.1],
  animation: { rig: ref("base/anim/person-rig"), libraries: [ref("base/anim/quaternius-ual/ual1-in-place")], compress: true },
  provenance: { source: "origingame gateway: gpt-image-2.6-sunburst, hy-3d-3.6", licence: "generated" },
});
