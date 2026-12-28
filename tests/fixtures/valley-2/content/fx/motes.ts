import { file } from "@origingame/engine/author";

// Midges and seed fluff hanging in the morning sun, seen where the light comes through them.
export default file.particles({
  maxParticles: 420, rate: 42, prewarm: true, lifetime: [7, 11],
  shape: { kind: "box", halfExtents: [16, 3, 16] }, spread: 180, speed: [0.02, 0.12], size: [0.006, 0.02],
  gravity: [0, 0, 0], drag: 1.2, wind: 0.16, noise: { strength: 0.5, frequency: 0.5, scroll: 0.2 },
  color: { kind: "literal", rgba: [1, 0.93, 0.74, 0.75] },
  colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [0.85, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  look: { kind: "medium", phase: 0.75 },
});
