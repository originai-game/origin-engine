import { file, ref } from "@origingame/engine/author";

export default file.import({
  kind: "model",
  source: "assets/models/commando.glb",
  pivot: "bottom",
  height: 1.82,
  relaxSkin: true,
  lods: [1, 0.5],
  animation: {
    libraries: [ref("base/anims/soldier-clips")],
  },
});
