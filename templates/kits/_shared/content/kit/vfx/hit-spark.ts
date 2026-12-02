import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 0.38,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [],
  elements: [
    {
      at: 0,
      life: 0,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "emitter",
        seed: 0,
        asset: ref("base/kit/vfx/emitters/sparks"),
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
        color: [1, 0.96, 0.88, 1],
        size: { kind: "curve", keys: [[0, 0.36], [1, 0]] },
      },
    },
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
        color: [1, 1, 1, 0.92],
        effect: ref("base/kit/vfx/flat"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.14], [0.45, 0.56], [1, 0.78]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 1], [1, 1, 1, 1], [1, 1, 1, 0]],
            height: [0, 0],
            inner: 0.74,
            length: 360,
            segments: 6,
            start: 0,
          },
        },
        spin: [0, 0, 90],
      },
    },
  ],
});
