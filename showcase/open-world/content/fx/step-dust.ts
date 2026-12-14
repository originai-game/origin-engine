import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 0.6,
  elements: [{ offset: [0, 0.06, 0], node: { kind: "emitter", asset: ref("base/fx/loose-soil") } }],
});
