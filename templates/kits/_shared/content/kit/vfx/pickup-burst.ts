import { file, ref } from "@origingame/engine/author";

// A reward: motes of light rising, a soft glow, two turned diamonds
// spinning open into a twinkle and a small light; nothing shakes.
export default file.vfx({
  duration: 0.9,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [],
  elements: [
    {
      at: 0,
      life: 0,
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/pickup") },
    },
    {
      at: 0,
      life: 0.22,
      node: {
        kind: "glow",
        color: [3, 3, 3, 1],
        size: { kind: "curve", keys: [[0, 0.35], [1, 0.7]] },
      },
    },
    {
      at: 0,
      life: 0.3,
      node: {
        kind: "light",
        color: [1, 1, 1],
        distance: 2.5,
        intensity: { kind: "curve", keys: [[0, 7], [1, 0]] },
      },
    },
    {
      at: 0,
      life: 0.3,
      node: {
        kind: "mesh",
        color: [3, 3, 3, 1],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.12], [0.35, 0.62], [1, 0.85]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.8,
            segments: 4,
            start: 45,
          },
        },
        spin: [0, 0, 140],
      },
    },
    {
      at: 0.08,
      life: 0.26,
      node: {
        kind: "mesh",
        color: [2.2, 2.2, 2.2, 0.9],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.1], [0.4, 0.5], [1, 0.7]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.86,
            segments: 4,
            start: 0,
          },
        },
        spin: [0, 0, -100],
      },
    },
  ],
});
