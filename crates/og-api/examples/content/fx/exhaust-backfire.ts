import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// One pop of unburnt fuel at the end of a tail pipe (og.Exhaust.backfire): a torn flash thrown out along the pipe,
// gone in a tenth of a second, then a few sparks and a wisp of soot. Its fire has no exposure weight: a night's
// exposure does not make it brighter than a noon's.
const out = { looping: false, rate: 0, gravity: [0, 0, 0], inheritVelocity: 1 } as const;
const fire = { kind: "emissive", exposureWeight: 0 } as const;
const torn = { ...out, space: "local", look: fire } as const;

export default file.vfx({
  duration: 0.6,
  elements: [
    // The jet's hot root, blue at the pipe.
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...torn, shape: { kind: "cone", angleDegrees: 3, radius: 0.02 }, bursts: [{ time: 0, count: 10 }], maxParticles: 10, lifetime: [0.03, 0.06], speed: [3, 9], drag: 6,
      size: [0.05, 0.09], align: { kind: "velocity", stretch: 0.035 }, color: [3, 2.2, 2.4, 1], colorOverLife: [[0, [0.6, 0.9, 2, 1]], [0.4, [1, 0.8, 0.4, 0.8]], [1, [0.8, 0.3, 0.1, 0]]] } } },
    // Its tongues, each its own way and length, thrown about as they go out.
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...torn, shape: { kind: "cone", angleDegrees: 13, radius: 0.03 }, bursts: [{ time: 0, count: 24 }], maxParticles: 24, lifetime: [0.035, 0.1], speed: [3, 15], drag: 9,
      size: [0.03, 0.1], sizeOverLife: [[0, 0.5], [0.3, 1], [1, 0.25]], align: { kind: "velocity", stretch: 0.03 }, noise: { strength: 90, frequency: 7 }, color: [4, 1.3, 0.18, 1], colorOverLife: [[0, [1, 1.2, 1.6, 1]], [0.35, [1, 1, 1, 0.9]], [1, [0.6, 0.2, 0.1, 0]]] } } },
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...out, shape: { kind: "cone", angleDegrees: 14, radius: 0.02 }, bursts: [{ time: 0.02, count: 12 }], maxParticles: 12, lifetime: [0.15, 0.5], speed: [2, 9], drag: 3, gravity: [0, -7, 0],
      size: [0.016, 0.03], align: { kind: "velocity", stretch: 0.02 }, look: fire, color: [9, 3.2, 0.6, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.7, [0.8, 0.5, 0.3, 1]], [1, [0.5, 0.2, 0.1, 0]]] } } },
    { at: 0.07, rotate: [90, 0, 0], offset: [0, 0, 0.15], node: { kind: "emitter", asset: { ...out, shape: { kind: "cone", angleDegrees: 10, radius: 0.03 }, bursts: [{ time: 0, count: 5 }], maxParticles: 5, lifetime: [0.45, 0.8], speed: [0.5, 1.6], drag: 3,
      size: [0.3, 0.5], sizeOverLife: [[0, 0.4], [0.3, 1], [1, 1.8]], rotation: [0, 360], look: { kind: "medium" }, color: [0.4, 0.4, 0.42, 0.6], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] } } },
    { life: 0.09, offset: [0, 0, 0.35], node: { kind: "light", color: [1, 0.55, 0.25], distance: 4, exposureWeight: 0, intensity: curve([0, 3], [0.4, 1.6], [1, 0]) } },
  ],
});
