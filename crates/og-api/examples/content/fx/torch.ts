import { file, ref } from "@origingame/engine/author";

// The burning head of a torch: the campfire's flames (textures/campfire.ts, fx/campfire.ts) small and carried along with
// it, a spark now and then, a wisp of smoke and its flickering light. Put it on an entity at the torch's head.
// Also known as: torch, burning torch, wall torch, sconce, flaming torch

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const LOOP = 128 / 60;

const glow = (intensity: ReturnType<typeof curve>) => ({ offset: [0, 0.2, 0], node: { kind: "light", color: [1, 0.5, 0.19], distance: 9, intensity } }) as const;

export default file.vfx({
  duration: LOOP * 2,
  looping: true,
  elements: [
    { node: { kind: "emitter", asset: {
      space: "local", maxParticles: 8, rate: 3 / LOOP, prewarm: true, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], lifetime: [LOOP, LOOP], size: [0.42, 0.5], pivot: [0, -0.42],
      align: { kind: "upright", axis: [0, 1, 0] }, softDistance: 0, sheet: { columns: 8, rows: 8, mode: { kind: "life" }, blend: true }, texture: ref("base/textures/campfire#emission"),
      look: { kind: "emissive", opacity: 0.6 }, color: [8, 6.5, 5, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.3, [1, 1, 1, 0]], [0.5, [1, 1, 1, 1]], [0.8, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { offset: [0, 0.1, 0], node: { kind: "emitter", asset: {
      maxParticles: 12, rate: 4, shape: { kind: "cone", angleDegrees: 20, radius: 0.03 }, speed: [0.3, 0.9], gravity: [0, 0.5, 0], drag: 0.5, wind: 0.4, lifetime: [0.4, 1.2], size: [0.004, 0.008],
      noise: { strength: 3, frequency: 2 }, look: { kind: "emissive" }, color: [12, 4, 0.8, 1], colorOverLife: [[0, [1, 1, 1, 1]], [1, [0.3, 0.1, 0.05, 0]]],
    } } },
    { offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      maxParticles: 30, rate: 9, prewarm: true, shape: { kind: "cone", angleDegrees: 6, radius: 0.03 }, speed: [0.4, 0.7], gravity: [0, 0.1, 0], drag: 0.3, wind: 0.5, lifetime: [1.5, 3], size: [0.1, 0.2],
      sizeOverLife: [[0, 0.5], [1, 3]], rotation: [0, 360], look: { kind: "medium" }, color: [0.36, 0.36, 0.38, 0.05], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: 0, life: LOOP, ...glow(curve([0, 0.8], [0.14, 1.05], [0.3, 0.7], [0.44, 0.95], [0.66, 0.8], [0.8, 1.1], [0.9, 0.75], [1, 0.9])) },
    { at: LOOP, life: LOOP, ...glow(curve([0, 0.9], [0.12, 0.75], [0.3, 1], [0.42, 0.75], [0.56, 1.05], [0.7, 0.85], [0.84, 1.05], [1, 0.8])) },
  ],
});
