import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 2.4,
  elements: [{ offset: [0, 0.45, 0], node: { kind: "emitter", asset: ref("base/fx/meadow-seeds") } }],
});
