import { file, ref } from "@origingame/engine/author";

// A burst of power: a core flash and light, two rings snapping outwards
// and sparks with falling embers. Kits use it for heals, boosts, level-ups
// and laps as well as kills, so the explosion's aftermath is behind `blast`
// (0 by default; 1 a full blast): a puff of lit dust, a heat shimmer,
// camera trauma and a scorch on the ground, all scaled by it.
export default file.vfx({
  duration: 1.2,
  looping: false,
  events: [{ name: "impact", time: 0 }],
  params: [{ name: "blast", default: 0 }],
  elements: [
    {
      at: 0,
      life: 0.06,
      node: {
        kind: "glow",
        color: [10, 10, 10, 1],
        size: { kind: "curve", keys: [[0, 0.4], [1, 0.3]] },
      },
    },
    {
      at: 0,
      life: 0.14,
      node: {
        kind: "glow",
        color: [5, 4.8, 4.5, 1],
        size: { kind: "curve", keys: [[0, 0.7], [1, 1.25]] },
      },
    },
    {
      at: 0,
      life: 0.22,
      node: {
        kind: "light",
        color: [1, 0.9, 0.75],
        distance: 5,
        intensity: { kind: "curve", keys: [[0, 22], [0.25, 8], [1, 0]] },
      },
    },
    {
      at: 0,
      life: 0.42,
      node: {
        kind: "mesh",
        color: [3.5, 3.5, 3.5, 1],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.2], [0.25, 1], [1, 1.55]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.4,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.8,
            segments: 48,
          },
        },
        spin: [0, 0, 45],
      },
    },
    {
      at: 0.05,
      life: 0.34,
      node: {
        kind: "mesh",
        color: [2, 2, 2, 0.8],
        effect: ref("base/kit/vfx/shock"),
        faceCamera: true,
        scale: { kind: "curve", keys: [[0, 0.12], [0.4, 0.8], [1, 1.15]] },
        shape: {
          kind: "ring",
          ring: {
            band: 0.5,
            colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
            inner: 0.88,
            segments: 32,
          },
        },
        spin: [0, 0, -60],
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
    // The blast's aftermath.
    {
      at: 0.03,
      life: 0,
      when: "blast",
      amount: "blast",
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/smoke") },
    },
    {
      at: 0,
      life: 0,
      when: "blast",
      amount: "blast",
      node: { kind: "emitter", seed: 0, asset: ref("base/kit/vfx/emitters/heat") },
    },
    {
      at: 0,
      life: 0,
      when: "blast",
      amount: "blast",
      node: { kind: "shake", trauma: 0.3 },
    },
    // An untextured decal is a solid square: three turned squares make a
    // soft-cornered star, darkest where they overlap.
    {
      at: 0.02,
      life: 1.15,
      when: "blast",
      amount: "blast",
      node: {
        kind: "decal",
        angleFade: 60,
        color: [0.05, 0.045, 0.04, 0.3],
        fade: 0.7,
        roughness: 1,
        size: [1.4, 2, 1.4],
        turn: [0, 0],
      },
    },
    {
      at: 0.02,
      life: 1.15,
      when: "blast",
      amount: "blast",
      node: {
        kind: "decal",
        angleFade: 60,
        color: [0.05, 0.045, 0.04, 0.3],
        fade: 0.7,
        roughness: 1,
        size: [1.4, 2, 1.4],
        turn: [30, 30],
      },
    },
    {
      at: 0.02,
      life: 1.15,
      when: "blast",
      amount: "blast",
      node: {
        kind: "decal",
        angleFade: 60,
        color: [0.04, 0.035, 0.03, 0.35],
        fade: 0.7,
        roughness: 1,
        size: [0.9, 2, 0.9],
        turn: [60, 60],
      },
    },
  ],
});
