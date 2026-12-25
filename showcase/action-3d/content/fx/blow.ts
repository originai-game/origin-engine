import { file } from "@origingame/engine/author";

// The weight of a blow on the revenant: a moment held, the view jolted. `swing` 0 is a
// knife's or a cinder's, which holds nothing.
export default file.vfx({
  duration: 0.1,
  params: [{ name: "swing", default: 1 }],
  elements: [
    { life: 0.05, when: "swing", node: { kind: "hit-stop" } },
    { node: { kind: "shake", trauma: 0.22 } },
  ],
});
