import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 0.24,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [],
  elements: [
    {
      at: 0,
      life: 0.22,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "mesh",
        blend: "alpha",
        color: [1, 1, 1, 0.95],
        effect: ref("base/kit/vfx/flat"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.35], [0.3, 1.05], [1, 1.25]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            height: [0, 0],
            inner: 0.58,
            length: 145,
            segments: 12,
            start: -72,
          },
        },
        spin: [0, 0, -420],
      },
    },
    {
      at: 0,
      life: 0.12,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "glow",
        color: [1, 1, 1, 0.8],
        size: { kind: "curve", keys: [[0, 0.26], [1, 0]] },
      },
    },
  ],
});
