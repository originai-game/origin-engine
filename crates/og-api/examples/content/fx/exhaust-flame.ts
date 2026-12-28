import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// What burns at the end of a tail pipe while the throttle is held (og.Exhaust.flame): a jet along +Z,
// blue where it leaves the pipe and orange where it tears, alike by day and at night (exposureWeight). It loops until
// the pipe lets it go.
const jet = { shape: { kind: "cone", angleDegrees: 3, radius: 0.02 }, space: "local", gravity: [0, 0, 0], align: { kind: "velocity", stretch: 0.03 }, look: { kind: "emissive", exposureWeight: 0 } } as const;

export default file.vfx({
  duration: 1,
  looping: true,
  elements: [
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...jet, rate: 220, maxParticles: 40, lifetime: [0.03, 0.07], speed: [4, 6], size: [0.05, 0.08], sizeOverLife: [[0, 0.8], [0.3, 1], [1, 0.1]],
      color: [0.5, 1.1, 5, 1], colorOverLife: [[0, [1, 1, 1, 0.9]], [1, [0.6, 0.5, 0.4, 0]]] } } },
    { rotate: [90, 0, 0], offset: [0, 0, 0.1], node: { kind: "emitter", asset: { ...jet, rate: 160, maxParticles: 40, lifetime: [0.05, 0.14], speed: [3, 5.5], size: [0.05, 0.12], sizeOverLife: [[0, 0.5], [0.4, 1], [1, 0.2]],
      rotation: [0, 360], noise: { strength: 30, frequency: 6 }, color: [5, 1.5, 0.2, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.25, [1, 1, 1, 0.9]], [1, [0.7, 0.3, 0.2, 0]]] } } },
    { life: 1, offset: [0, 0, 0.25], node: { kind: "light", color: [1, 0.5, 0.2], distance: 2.5, exposureWeight: 0, intensity: curve([0, 0.8], [0.2, 0.55], [0.45, 0.9], [0.7, 0.6], [1, 0.8]) } },
  ],
});
