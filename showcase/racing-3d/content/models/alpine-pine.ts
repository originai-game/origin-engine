import { file } from "@origingame/engine/author";

export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [{ name: "alpine-pine", input: { kind: "plant", desc: {
  kind: "pine", seed: 31, trunk: { length: 7, radius: 0.18, children: 48 },
  branch1: { angle: 86, length: 2.5, children: 8 }, branch2: { length: 0.9 },
  leaves: { count: 10, size: 0.72, width: 0.95, color: [0.055, 0.12, 0.085], color2: [0.12, 0.23, 0.115] },
} } }] } });
