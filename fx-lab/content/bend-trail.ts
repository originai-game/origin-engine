import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.4, elements: [
  { life: 1.2, rotate: [90, 0, 0], node: { kind: "trail", orbit: [0.9, 1.4], width: [0.55, 0.1], lifetime: 0.4, look: { kind: "distortion", strength: 0.015 } } },
] });
