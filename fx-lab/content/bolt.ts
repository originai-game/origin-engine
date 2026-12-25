import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1, elements: [
  { life: 0.8, offset: [0, 2.6, 0], node: { kind: "beam", to: [0.3, -4.2, 0], width: 0.09, color: [2, 4, 9, 1], jitter: 0.35, jitterRate: 14, forks: 7 } },
] });
