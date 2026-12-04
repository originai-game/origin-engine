import { file, ref } from "@origingame/engine/author";

// A bolt between two points: a white-hot core inside a wide halo, both
// brightest at the ends, narrowing in two steps (a beam has no width over
// its life), with a muzzle flash, a ring and a light where it starts.
export default file.vfx({
  duration: 0.22,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [{ name: "length", default: 6 }],
  elements: [
    {
      at: 0,
      life: 0.07,
      node: {
        kind: "beam",
        color: [8, 8, 8, 1],
        effect: ref("base/kit/vfx/beam"),
        jitter: 0.01,
        segments: 4,
        stretch: "length",
        to: [0, 0, -1],
        width: 0.07,
      },
    },
    {
      at: 0.07,
      life: 0.08,
      node: {
        kind: "beam",
        color: [4, 4, 4, 1],
        effect: ref("base/kit/vfx/beam"),
        jitter: 0.02,
        segments: 4,
        stretch: "length",
        to: [0, 0, -1],
        width: 0.035,
      },
    },
    {
      at: 0,
      life: 0.12,
      node: {
        kind: "beam",
        color: [1.4, 1.4, 1.4, 0.5],
        effect: ref("base/kit/vfx/beam"),
        jitter: 0.03,
        segments: 4,
        stretch: "length",
        to: [0, 0, -1],
        width: 0.26,
      },
    },
    {
      at: 0.12,
      life: 0.08,
      node: {
        kind: "beam",
        color: [0.6, 0.6, 0.6, 0.35],
        effect: ref("base/kit/vfx/beam"),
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
      node: {
        kind: "glow",
        color: [5, 5, 5, 1],
        size: { kind: "curve", keys: [[0, 0.5], [1, 0.8]] },
      },
    },
    {
      at: 0,
      life: 0.14,
      node: {
        kind: "mesh",
        color: [3, 3, 3, 1],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.1], [0.3, 0.38], [1, 0.5]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.8,
            segments: 24,
          },
        },
        spin: [0, 0, 90],
      },
    },
    {
      at: 0,
      life: 0.12,
      node: {
        kind: "light",
        color: [1, 1, 1],
        distance: 4,
        intensity: { kind: "curve", keys: [[0, 14], [1, 0]] },
      },
    },
  ],
});
