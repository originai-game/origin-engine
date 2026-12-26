import { file, ref } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/characters/detective.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.5, 0.2],
  animation: { rig: ref("base/anim/person-rig"), libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/anim/stand")], compress: true },
});
