import { file } from "@origingame/engine/author";

// Supper smoke from a farmhouse chimney: a thin blue-grey thread that rises,
// leans with the breeze, widens and is gone some fifteen metres up.
export default file.vfx({
  duration: 60, looping: true,
  elements: [{ at: 0, life: 60, node: { kind: "emitter", asset: {
    maxParticles: 220, rate: 10, looping: true, duration: 60, prewarm: true,
    shape: { kind: "cone", angleDegrees: 7, radius: 0.12 },
    lifetime: [9, 14], speed: [0.75, 1.15], size: [0.45, 0.7],
    sizeOverLife: [[0, 0.7], [0.15, 1.6], [0.5, 3.6], [1, 6.5]],
    colorOverLife: [[0, [1, 1, 1, 0]], [0.04, [1, 1, 1, 0.2]], [0.3, [1, 1, 1, 0.12]], [1, [1, 1, 1, 0]]],
    color: [0.62, 0.66, 0.72, 0.8], rotation: [0, 360], angularVelocity: [-12, 12],
    gravity: [0, 0.03, 0], drag: 0.12, wind: 0.45, noise: { strength: 0.16, frequency: 0.25, scroll: 0.2 },
    look: { kind: "medium", phase: 0.45, thick: 0.1 },
  } } }],
});
