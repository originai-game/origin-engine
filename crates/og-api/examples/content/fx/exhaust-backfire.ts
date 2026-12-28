import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// One pop of unburnt fuel at the end of a tail pipe (og.Exhaust.backfire): over in an eighth of a second,
// with a few sparks and a wisp of soot left on the road after it.
const out = { looping: false, rate: 0, gravity: [0, 0, 0], shape: { kind: "cone", angleDegrees: 16, radius: 0.03 }, inheritVelocity: 1 } as const;

export default file.vfx({
  duration: 0.6,
  elements: [
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...out, space: "local", bursts: [{ time: 0, count: 26 }], maxParticles: 26, lifetime: [0.05, 0.15], speed: [1, 5], drag: 6, size: [0.12, 0.3], sizeOverLife: [[0, 0.35], [0.4, 1], [1, 0.5]],
      rotation: [0, 360], look: { kind: "emissive", opacity: 0.3 }, color: [6, 2, 0.3, 1], colorOverLife: [[0, [1, 1.2, 2.5, 1]], [0.3, [1, 1, 1, 0.9]], [1, [0.5, 0.2, 0.1, 0]]] } } },
    { rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...out, bursts: [{ time: 0.01, count: 9 }], maxParticles: 9, lifetime: [0.15, 0.4], speed: [3, 9], drag: 2, gravity: [0, -6, 0], size: [0.012, 0.022],
      align: { kind: "velocity", stretch: 0.02 }, look: { kind: "emissive" }, color: [9, 3.2, 0.6, 1] } } },
    { at: 0.05, rotate: [90, 0, 0], node: { kind: "emitter", asset: { ...out, bursts: [{ time: 0, count: 5 }], maxParticles: 5, lifetime: [0.4, 0.8], speed: [0.6, 1.8], drag: 3, size: [0.2, 0.36], sizeOverLife: [[0, 0.5], [1, 1.7]],
      rotation: [0, 360], look: { kind: "medium" }, color: [0.05, 0.05, 0.05, 0.35], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] } } },
    { life: 0.1, offset: [0, 0, 0.3], node: { kind: "light", color: [1, 0.55, 0.25], distance: 5, intensity: curve([0, 5], [0.4, 2.5], [1, 0]) } },
  ],
});
