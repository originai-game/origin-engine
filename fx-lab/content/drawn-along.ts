import { file, ref } from "@origingame/engine/author";
// One drawn jet, held: ahead, to the left, and up at an angle.
const jet = ref("base/jet-book");
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, offset: [0, 1.2, 0], node: { kind: "flipbook", asset: jet, size: 4.5, along: [0, 0, 1] } },
  { life: 1.6, offset: [0, 1.2, 0], node: { kind: "flipbook", asset: jet, size: 4.5, along: [-1, 0, 0] } },
  { life: 1.6, offset: [0, 1.2, 0], node: { kind: "flipbook", asset: jet, size: 4.5, along: [0.3, 1, -0.6] } },
] });
