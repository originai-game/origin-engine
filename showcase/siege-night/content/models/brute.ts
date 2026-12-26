import { file, ref } from "@origingame/engine/author";

// A horned heavy of the horde.
export default file.import({
  kind: "model",
  source: "assets/characters/brute.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.14, 0.04],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/models/brawler-clips")] },
});
