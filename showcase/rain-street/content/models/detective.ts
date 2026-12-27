import { file, ref } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/characters/detective.glb",
  provenance: { source: "Gait clips: The 100STYLE Dataset - Ian Mason, https://www.ianxmason.com/100style/, changed (see NOTICE)", licence: "Gait clips: CC-BY-4.0" },
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
  animation: { rig: ref("base/anim/person-rig"), libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/anim/stand")], compress: true },
});
