import { file, ref } from "@origingame/engine/author";

// The Bellbreaker, 4.6 m tall.
export default file.import({
  kind: "model",
  source: "assets/characters/warlord.glb",
  relaxSkin: true,
  streamTextures: true,
  lods: [1, 0.4, 0.12],
  animation: { compress: true, libraries: [ref("base/anim/quaternius-ual/ual1-in-place"), ref("base/models/brawler-clips")] },
});
