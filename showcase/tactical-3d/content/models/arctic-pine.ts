import { file } from "@origingame/engine/author";

export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "arctic-pine", input: { kind: "plant", desc: {
  kind: "pine", seed: 13, trunk: { length: 6.4, radius: 0.16, children: 44 },
  branch1: { angle: 96, length: 2.1, children: 7 }, branch2: { length: 0.78 },
  leaves: { count: 10, size: 0.68, width: 0.95, color: [0.07, 0.15, 0.125], color2: [0.36, 0.46, 0.48] },
} } }] } });
