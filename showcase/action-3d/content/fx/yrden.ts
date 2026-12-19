import { file, ref } from "@origingame/engine/author";

// Yrden, the sign of the trap, while it holds: a violet sigil burning on the
// ground, its rim a turning ring with six pillars of light, glyph-motes
// rising inside it.
export default file.vfx({
  duration: 2,
  looping: true,
  events: [],
  params: [],
  elements: [
    {
      at: 0,
      life: 2,
      node: { kind: "decal", angleFade: 70, color: [0.3, 0.1, 0.5, 0.95], emissive: [1.3, 0.38, 2.9], fade: 0, normalScale: 1, size: [5.2, 1, 5.2], texture: ref("base/vfx/cinematic-realism/textures/sigil"), turn: [0, 0], uv: [0, 0, 1, 1], wet: false },
    },
    {
      at: 0,
      life: 2,
      offset: [0, 0.04, 0],
      rotate: [-90, 0, 0],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [1.8, 0.6, 3.8, 1],
        effect: ref("base/vfx/cinematic-realism/beam"),
        faceCamera: false,
        scale: 2.5,
        shape: { kind: "ring", ring: { band: 0.5, colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]], height: [0, 0], inner: 0.93, length: 360, segments: 96, start: 0 } },
        spin: [0, 0, -25],
      },
    },
    // The veil: a low wall of light on the rim.
    {
      at: 0,
      life: 2,
      offset: [0, 0.02, 0],
      rotate: [-90, 0, 0],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [0.9, 0.3, 2.2, 1],
        effect: { alpha: 0.1, doubleSided: true, noise: { channel: "red", uv: { offset: [0, 0], polar: false, scroll: [0.1, -0.5], tile: [10, 1], rotate: 0 } }, erosion: 0.5, erosionSoftness: 0.5, softDepth: 0.15 },
        faceCamera: false,
        scale: 2.5,
        shape: { kind: "ring", ring: { band: 0, colors: [[1, 1, 1, 1], [1, 1, 1, 0.5], [1, 1, 1, 0]], height: [0, 0.3], inner: 0.96, length: 360, segments: 96, start: 0 } },
        spin: [0, 0, 12],
      },
    },
    { at: 0, life: 2, offset: [0.0, 0.02, 2.35], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 2, offset: [2.035, 0.02, 1.175], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 2, offset: [2.035, 0.02, -1.175], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 2, offset: [0.0, 0.02, -2.35], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 2, offset: [-2.035, 0.02, -1.175], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 2, offset: [-2.035, 0.02, 1.175], node: { kind: "beam", color: [1.5, 0.5, 3.2, 0.55], effect: ref("base/vfx/cinematic-realism/beam"), jitter: 0, segments: 1, to: [0, 1.9, 0], width: 0.2 } },
    { at: 0, life: 0, offset: [0, 0.02, 0], node: { kind: "emitter", seed: 0, asset: ref("base/fx/yrden-motes") } },
    { at: 0, life: 2, offset: [0, 0.3, 0], node: { kind: "glow", color: [0.9, 0.3, 2, 0.08], size: 2.2 } },
    { at: 0, life: 2, offset: [0, 0.9, 0], node: { kind: "light", color: [0.68, 0.36, 1], distance: 8, intensity: 7 } },
  ],
});
