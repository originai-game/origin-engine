import { file, ref } from "@origingame/engine/author";

export default file.import({
  kind: "model", source: "assets/models/guide.glb", pivot: "bottom", height: 1.75,
  smoothNormals: true, importEmissive: false, relaxSkin: true, streamTextures: true,
  animation: {
    libraries: [ref("base/anim/quaternius-ual/ual1-in-place")],
    footIkByClip: { Swim_Idle_Loop: false, Swim_Fwd_Loop: false },
  },
});
