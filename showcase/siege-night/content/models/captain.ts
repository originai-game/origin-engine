import { file, ref } from "@origingame/engine/author";

// The gate captain: his blows and gait are the swordsman's clips, his gestures the humanoid library's.
export default file.import({
  kind: "model",
  source: "assets/characters/captain.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.12],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/models/swordsman-clips")] },
});
