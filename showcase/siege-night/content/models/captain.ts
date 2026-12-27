import { file, ref } from "@origingame/engine/author";

// The gate captain, moved by the humanoid library's clips.
export default file.import({
  kind: "model",
  source: "assets/characters/captain.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.12],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/anim/quaternius-ual/ual2-in-place")] },
});
