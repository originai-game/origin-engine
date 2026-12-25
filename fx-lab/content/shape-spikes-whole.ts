import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [0, -1.7, 0], node: { kind: "solid", shape: { kind: "spikes", count: 5, spread: 200, height: [0.8, 2.6], width: [0.5, 1], broken: 0 }, surface: { color: [0.3, 0.27, 0.24], roughness: 0.9 },
    scale: { kind: "curve", keys: [[0, 0.1], [0.08, 1], [1, 1]] }, fade: 0.3 } },
] });
