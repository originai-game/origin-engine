import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.5, elements: [
  { life: 1.4, offset: [-1.3, -0.3, 0], node: { kind: "beam", to: [2.6, 0.5, 0], width: 0.05, color: [5, 2, 8, 1], jitterRate: 20, forks: 3 } },
] });
