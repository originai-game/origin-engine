import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 0.18,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [{ name: "length", default: 6 }],
  elements: [
    {
      at: 0,
      life: 0.14,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "beam",
        color: [1, 1, 1, 1],
        effect: ref("base/kit/vfx/flat"),
        jitter: 0.03,
        segments: 4,
        stretch: "length",
        to: [0, 0, -1],
        width: 0.14,
      },
    },
    {
      at: 0,
      life: 0.1,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "glow",
        color: [1, 1, 1, 1],
        size: { kind: "curve", keys: [[0, 0.34], [1, 0]] },
      },
    },
  ],
});
