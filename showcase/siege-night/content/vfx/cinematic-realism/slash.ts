import { file, ref } from '@origingame/engine/author';

// Use the +Z arc at the pivot, or solo: ["trail"] at a moving tip with trailTarget at the grip.
export default file.vfx({
  duration: 0.4,
  looping: false,
  events: [{ name: "impact", time: 0.06 }],
  params: [{ name: "arc", default: 1 }, { name: "trail", default: 0 }],
  elements: [
    {
      when: "arc", at: 0, life: 0.16, rotate: [90, 0, 0],
      node: {
        kind: "mesh", effect: ref("base/vfx/cinematic-realism/slash-arc"),
        color: [4, 4.6, 5.2, 1], spin: [0, 0, 750],
        scale: { kind: "curve", keys: [[0, 0.9], [0.4, 1], [1, 1.04]] },
        shape: { kind: "ring", ring: {
          start: 3, length: 84, segments: 48, inner: 0.78, band: 0.87,
          colors: [[1, 1, 1, 0], [1, 1, 1, 1], [0.35, 0.56, 1, 0]],
        } },
      },
    },
    {
      when: "arc", at: 0.025, life: 0.19, rotate: [90, 0, 0],
      node: {
        kind: "mesh", effect: ref("base/vfx/cinematic-realism/slash-arc"),
        color: [1.2, 1.8, 2.5, 0.65], spin: [0, 0, 660],
        scale: { kind: "curve", keys: [[0, 0.8], [1, 0.98]] },
        shape: { kind: "ring", ring: {
          start: 6, length: 72, segments: 36, inner: 0.94, band: 0.7,
          colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]],
        } },
      },
    },
    {
      when: "arc", at: 0.04, life: 0, offset: [0, 0, 0.85],
      node: { kind: "emitter", asset: ref("base/vfx/cinematic-realism/emitters/slash-air") },
    },
    {
      when: "trail", at: 0, life: 0.17,
      node: {
        kind: "trail", lifetime: 0.105, width: [0.062, 0.004],
        color: [0.78, 1.04, 1.4, 0.42], tailColor: [0.14, 0.28, 0.5, 0],
      },
    },
    {
      when: "trail", at: 0, life: 0.17,
      node: {
        kind: "trail", lifetime: 0.12, width: [0.24, 0.012],
        color: [0.28, 0.56, 0.84, 0.16], tailColor: [0.08, 0.2, 0.36, 0],
      },
    },
    {
      when: "trail", at: 0, life: 0.17,
      node: {
        kind: "trail", lifetime: 0.15, width: [0.82, 0.03],
        color: [0.12, 0.3, 0.56, 0.075], tailColor: [0.04, 0.12, 0.31, 0],
      },
    },
    {
      when: "trail", at: 0.06, life: 0,
      node: { kind: "emitter", asset: ref("base/vfx/cinematic-realism/emitters/slash-air") },
    },
  ],
});
