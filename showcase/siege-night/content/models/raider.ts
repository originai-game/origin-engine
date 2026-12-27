import { file, ref } from "@origingame/engine/author";

// A raider of the horde, met by the hundred.
export default file.import({
  kind: "model",
  source: "assets/characters/raider.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.14, 0.04],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place")] },
});
