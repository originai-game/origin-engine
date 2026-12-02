import { file, ref } from "@origingame/engine/author";

export default file.vfx({
  duration: 0.58,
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
        asset: ref("base/kit/vfx/emitters/pickup"),
      },
    },
    {
      at: 0,
      life: 0.38,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "mesh",
        blend: "alpha",
        color: [1, 1, 1, 0.9],
        effect: ref("base/kit/vfx/flat"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.15], [0.35, 0.62], [1, 0]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 1], [1, 1, 1, 0.9], [1, 1, 1, 0]],
            height: [0, 0],
            inner: 0.82,
            length: 360,
            segments: 4,
            start: 45,
          },
        },
        spin: [0, 0, 140],
      },
    },
    {
      at: 0,
      life: 0.2,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "glow",
        color: [1, 1, 1, 0.85],
        size: { kind: "curve", keys: [[0, 0.32], [1, 0]] },
      },
    },
  ],
});
