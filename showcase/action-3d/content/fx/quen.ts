import { file, ref } from "@origingame/engine/author";

// Quen, the sign of the shield, while it holds: two gold shells turning
// against each other about the caster, a ring where they meet the ground,
// sparks that circle it and flecks that lift from it.
const shell = (scale: number, spin: number, alpha: number) => ({
  at: 0,
  life: 2,
  offset: [0, 1, 0] as const,
  node: {
    kind: "mesh" as const,
    look: { kind: "emissive" as const },
    color: [1.1 * alpha, 0.72 * alpha, 0.18 * alpha, 1] as const,
    effect: ref("base/fx/quen-shell"),
    faceCamera: false,
    scale,
    shape: { kind: "sphere" as const },
    spin: [0, spin, 0] as const,
  },
});
export default file.vfx({
  duration: 2,
  looping: true,
  events: [],
  params: [],
  elements: [
    shell(2.45, 22, 1),
    shell(2.3, -34, 0.55),
    {
      at: 0,
      life: 2,
      offset: [0, 0.03, 0],
      rotate: [-90, 0, 0],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [2.6, 1.7, 0.4, 1],
        effect: ref("base/vfx/cinematic-realism/beam"),
        faceCamera: false,
        scale: 1.25,
        shape: { kind: "ring", ring: { band: 0.5, colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]], height: [0, 0], inner: 0.9, length: 360, segments: 64, start: 0 } },
        spin: [0, 0, 40],
      },
    },
    { at: 0, life: 2, offset: [0, 0.5, 0], node: { kind: "trail", color: [3, 2.1, 0.6, 1], effect: ref("base/vfx/cinematic-realism/tracer-body"), lifetime: 0.5, orbit: [1.22, 0.9], rise: 0.45, width: [0.05, 0] } },
    { at: 0, life: 2, offset: [0, 1.5, 0], node: { kind: "trail", color: [3, 2.1, 0.6, 1], effect: ref("base/vfx/cinematic-realism/tracer-body"), lifetime: 0.5, orbit: [1.1, -0.7], rise: -0.45, width: [0.05, 0] } },
    { at: 0, life: 0, offset: [0, 1, 0], node: { kind: "emitter", seed: 0, asset: ref("base/fx/quen-flecks") } },
    { at: 0, life: 2, offset: [0, 1.2, 0], node: { kind: "light", color: [1, 0.72, 0.3], distance: 6, intensity: 5 } },
  ],
});
