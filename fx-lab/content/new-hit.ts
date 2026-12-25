import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A blade lands on steel. The origin is the point struck, +Z the way the blow travels.
// One white point, the cut drawn through it, sparks that carry on with the blow, a wisp of grit.
export default file.vfx({
  duration: 0.6,
  events: [{ time: 0, name: "impact" }],
  elements: [
    { at: "impact", life: 0.06, node: { kind: "hit-stop" } },
    { at: "impact", node: { kind: "shake", trauma: 0.22 } },
    { at: "impact", life: 0.16, node: { kind: "light", color: [1, 0.62, 0.28], distance: 5, intensity: curve([0, 22], [0.3, 12], [1, 0]) } },
    // The point struck, and the blow drawn through it: needles of light, the long one on the line of the cut.
    { at: "impact", life: 0.03, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }], maxParticles: 1, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], softDistance: 0,
      lifetime: [0.12, 0.12], size: [3.2, 3.2], sizeOverLife: [[0, 0.6], [0.3, 1], [1, 0.6]], color: [0.7, 0.24, 0.06, 1], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 0.6, 0.4, 0]]],
    } } },
    { at: "impact", life: 0.12, rotate: [0, 0, 28], node: { kind: "mesh", shape: { kind: "sphere" }, size: [2.7, 0.08, 0.08], scale: curve([0, 0.45], [0.25, 1], [1, 1.12]),
      effect: { look: { kind: "emissive" }, color: [10, 6, 2.8, 1], fresnel: { power: 1.2, invert: true }, alpha: curve([0, 1], [0.45, 1], [1, 0]) } } },
    { at: "impact", life: 0.1, rotate: [0, 0, -48], node: { kind: "mesh", shape: { kind: "sphere" }, size: [1.1, 0.06, 0.06], scale: curve([0, 0.5], [0.3, 1], [1, 1]),
      effect: { look: { kind: "emissive" }, color: [9, 4.4, 1.6, 1], fresnel: { power: 1.2, invert: true }, alpha: curve([0, 1], [0.4, 1], [1, 0]) } } },
    { at: "impact", life: 0.12, node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", count: 20, length: [0.25, 1.05], width: 0.09, seed: 9 },
      scale: curve([0, 0.55], [0.3, 1], [1, 1.1]), effect: { look: { kind: "emissive" }, doubleSided: true, color: [5, 1.5, 0.25, 1], alpha: curve([0, 1], [0.5, 0.9], [1, 0]) } } },
    // Sparks: few fast streaks, many small ones that fall and bounce.
    { at: "impact", life: 0.05, rotate: [60, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 26 }], maxParticles: 26,
      shape: { kind: "cone", angleDegrees: 58, radius: 0.03 }, speed: [7, 17], drag: 5, gravity: [0, -9.8, 0], lifetime: [0.14, 0.32], size: [0.03, 0.055],
      align: { kind: "velocity", stretch: 0.07 }, color: [8, 2.3, 0.3, 1], sizeOverLife: [[0, 1], [0.6, 0.8], [1, 0]],
    } } },
    { at: "impact", life: 0.05, rotate: [50, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 26 }], maxParticles: 26,
      shape: { kind: "cone", angleDegrees: 75, radius: 0.05 }, speed: [2, 6], drag: 1.5, gravity: [0, -9.8, 0], lifetime: [0.3, 0.6], size: [0.018, 0.034],
      align: { kind: "velocity", stretch: 0.03 }, color: [7, 1.7, 0.18, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.5, [1, 0.6, 0.35, 1]], [1, [0.5, 0.1, 0.02, 0]]],
      collision: { against: "depth", bounce: 0.35 },
    } } },
    // Grit.
    { at: "impact", life: 0.05, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, looping: false, rate: 0, bursts: [{ time: 0, count: 8 }], maxParticles: 8,
      shape: { kind: "sphere", radius: 0.1 }, speed: [0.5, 1.6], drag: 4, lifetime: [0.3, 0.55], size: [0.3, 0.5], rotation: [0, 360],
      sizeOverLife: [[0, 0.5], [0.3, 1.2], [1, 1.8]], color: [0.62, 0.57, 0.52, 0.7], colorOverLife: [[0, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
