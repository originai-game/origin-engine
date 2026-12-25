import { file } from "@origingame/engine/author";

// A shock front: a shell of wind that grows outwards. The flags snap; the crates, without airDrag, stay.
export default file.vfx({ duration: 1.6, elements: [
  { life: 0.7, offset: [0, -1.5, 0], node: { kind: "wind", strength: { kind: "curve", keys: [[0, 16], [1, 5]] }, radius: { kind: "curve", keys: [[0, 0.5], [1, 9]] }, band: 2 } },
] });
