import { file, ref } from "@origingame/engine/author";

// A fire that keeps burning: a campfire, a bonfire, a brazier, a hearth. Tall tongues in the middle and low ones about
// them, sparks thrown up through them, a thin smoke that leans with the wind, and the light it throws, flickering.
// It stands on the ground at the entity (og.Vfx), some 1.6 m high: og.Transform.scale makes a brazier or a bonfire of it.
// It is seen by day and at night, and its light brings its own surroundings up without turning the moonlit land beyond
// black: it needs no og.PointLight beside it.
// Also known as: fire, campfire, camp fire, bonfire, burning fire, fireplace, hearth, brazier, flames

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const LOOP = 128 / 60;

// Each card plays the simulated fire (textures/campfire.ts) once and shows only the part in which it stands whole, fading
// in over the card before it: the fire never starts and never stops.
const flames = {
  prewarm: true, speed: [0, 0], gravity: [0, 0, 0], lifetime: [LOOP, LOOP], pivot: [0, -0.42], align: { kind: "upright", axis: [0, 1, 0] }, softDistance: 0.1,
  sheet: { columns: 8, rows: 8, mode: { kind: "life" }, blend: true }, texture: ref("base/textures/campfire#emission"), look: { kind: "emissive", opacity: 0.6 },
  colorOverLife: [[0, [1, 1, 1, 0]], [0.3, [1, 1, 1, 0]], [0.5, [1, 1, 1, 1]], [0.8, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
} as const;

// Its light, which flickers as a fire's does: two lines of keys after one another, so that it is long in coming round.
const glow = (intensity: ReturnType<typeof curve>) => ({ offset: [0, 0.7, 0], node: { kind: "light", color: [1, 0.5, 0.19], distance: 14, intensity } }) as const;

export default file.vfx({
  duration: LOOP * 2,
  looping: true,
  elements: [
    { offset: [0, 0.12, 0], node: { kind: "emitter", asset: { ...flames, maxParticles: 8, rate: 3 / LOOP, size: [1.5, 1.8], heightOverLife: [[0, 1.6], [1, 1.6]], color: [16, 12.5, 8, 1], shape: { kind: "point" } } } },
    { offset: [0, 0.08, 0], node: { kind: "emitter", asset: { ...flames, maxParticles: 12, rate: 5 / LOOP, size: [0.9, 1.3], color: [12, 9.5, 7, 1], shape: { kind: "ring", inner: 0.1, radius: 0.2 } } } },
    { offset: [0, 0.3, 0], node: { kind: "emitter", asset: {
      maxParticles: 60, rate: 14, prewarm: true, shape: { kind: "cone", angleDegrees: 16, radius: 0.16 }, speed: [0.8, 2.4], gravity: [0, 0.5, 0], drag: 0.5, wind: 0.4, lifetime: [0.6, 2.4], size: [0.008, 0.018],
      noise: { strength: 3.2, frequency: 1.6 }, look: { kind: "emissive" }, color: [12, 4, 0.8, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [0.8, 0.5, 0.35, 1]], [1, [0.3, 0.1, 0.05, 0]]],
    } } },
    { offset: [0, 1.1, 0], node: { kind: "emitter", asset: {
      maxParticles: 70, rate: 11, prewarm: true, shape: { kind: "cone", angleDegrees: 7, radius: 0.12 }, speed: [0.55, 0.95], gravity: [0, 0.1, 0], drag: 0.3, wind: 0.5, lifetime: [3.5, 6], size: [0.4, 0.7],
      sizeOverLife: [[0, 0.5], [0.4, 1.7], [1, 3.6]], rotation: [0, 360], angularVelocity: [-14, 14], look: { kind: "medium" }, color: [0.36, 0.36, 0.38, 0.06], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.5]], [1, [1, 1, 1, 0]]],
    } } },
    { at: 0, life: LOOP, ...glow(curve([0, 0.66], [0.12, 0.83], [0.26, 0.59], [0.38, 0.76], [0.6, 0.69], [0.72, 0.89], [0.88, 0.63], [1, 0.73])) },
    { at: LOOP, life: LOOP, ...glow(curve([0, 0.73], [0.1, 0.59], [0.22, 0.79], [0.4, 0.83], [0.56, 0.69], [0.7, 0.86], [0.86, 0.59], [1, 0.66])) },
  ],
});
