import { file, ref } from "@origingame/engine/author";

// A tall raider in a torn gambeson.
export default file.import({
  kind: "model",
  source: "assets/characters/horde-tall.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.14, 0.04],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place")] },
});
