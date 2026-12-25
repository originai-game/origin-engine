import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.4, elements: [
  { life: 1.2, offset: [0, -1.2, 0], node: { kind: "beam", to: [0, 2.4, 0], width: 0.7, look: { kind: "distortion", strength: 0.04 } } },
] });
