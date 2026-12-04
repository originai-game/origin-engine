import { file, ref } from "@origingame/engine/author";

// A strike landing: a white-hot pinpoint inside a tinted flash, a light that
// catches the surroundings for a few frames, a ring snapping outwards and
// streaking sparks with a few falling embers. `shake` (0 by default) adds
// camera trauma: kits already shake on real hits, and this effect also
// marks jumps, landings, drift and muzzles, which must not shake.
export default file.vfx({
  duration: 0.65,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [{ name: "shake", default: 0 }],
  elements: [
    {
      at: 0,
      life: 0.05,
      node: {
        kind: "glow",
        color: [10, 10, 10, 1],
        size: { kind: "curve", keys: [[0, 0.28], [1, 0.18]] },
      },
    },
    {
      at: 0,
      life: 0.1,
      node: {
        kind: "glow",
        color: [4, 3.8, 3.5, 1],
        size: { kind: "curve", keys: [[0, 0.55], [1, 0.95]] },
      },
    },
    {
      at: 0,
      life: 0.09,
      node: {
        kind: "light",
        color: [1, 0.9, 0.8],
        distance: 3.5,
        intensity: { kind: "curve", keys: [[0, 16], [0.3, 6], [1, 0]] },
      },
    },
    {
      at: 0,
      life: 0.18,
      node: {
        kind: "mesh",
        color: [3.5, 3.5, 3.5, 1],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.12], [0.3, 0.55], [1, 0.8]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.45,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.82,
            segments: 32,
          },
        },
        spin: [0, 0, 90],
      },
    },
    {
      at: 0,
      life: 0,
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/sparks") },
    },
    {
      at: 0,
      life: 0,
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/embers") },
    },
    {
      at: 0,
      life: 0,
      when: "shake",
      amount: "shake",
      node: { kind: "shake", trauma: 0.16 },
    },
  ],
});
