import { file, ref } from "@origingame/engine/author";

// A blade's swing: a sharp-edged arc whose outer edge burns hottest, a thin
// white-hot edge riding it, a fainter afterimage trailing, a flash, a light
// and a few embers thrown off. The arcs dissolve along the swing.
export default file.vfx({
  duration: 0.65,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [],
  elements: [
    {
      at: 0,
      life: 0.22,
      node: {
        kind: "mesh",
        color: [4, 4, 4, 1],
        effect: ref("base/kit/vfx/slash"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.45], [0.25, 1.05], [1, 1.2]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.8,
            colors: [[1, 1, 1, 1], [0.7, 0.7, 0.7, 0.6], [0.3, 0.3, 0.3, 0]],
            inner: 0.62,
            length: 150,
            segments: 24,
            start: -75,
          },
        },
        spin: [0, 0, -420],
      },
    },
    {
      at: 0,
      life: 0.12,
      node: {
        kind: "mesh",
        color: [8, 8, 8, 1],
        effect: ref("base/kit/vfx/slash"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.46], [0.45, 1.07], [1, 1.16]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.93,
            length: 150,
            segments: 24,
            start: -75,
          },
        },
        spin: [0, 0, -420],
      },
    },
    {
      at: 0.04,
      life: 0.2,
      node: {
        kind: "mesh",
        color: [1.5, 1.5, 1.5, 0.6],
        effect: ref("base/kit/vfx/slash"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.6], [1, 1.35]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.7,
            colors: [[1, 1, 1, 0.8], [0.6, 0.6, 0.6, 0.4], [0.3, 0.3, 0.3, 0]],
            inner: 0.5,
            length: 130,
            segments: 20,
            start: -55,
          },
        },
        spin: [0, 0, -300],
      },
    },
    {
      at: 0,
      life: 0.08,
      node: {
        kind: "glow",
        color: [3, 3, 3, 0.9],
        size: { kind: "curve", keys: [[0, 0.3], [1, 0.45]] },
      },
    },
    {
      at: 0,
      life: 0.1,
      node: {
        kind: "light",
        color: [1, 1, 1],
        distance: 3,
        intensity: { kind: "curve", keys: [[0, 8], [1, 0]] },
      },
    },
    {
      at: 0.03,
      life: 0,
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/embers") },
    },
  ],
});
