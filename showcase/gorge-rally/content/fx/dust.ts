import { file } from "@origingame/engine/author";

// Dry earth torn up by a wheel: hangs, spreads and drifts with the wind.
export default file.particles({
  look: { kind: "medium", phase: 0.35 }, maxParticles: 420, rate: 0, rateOverDistance: 3.2, looping: true, duration: 1,
  shape: { kind: "sphere", radius: 0.22, surface: false }, spread: 60, speed: [0.5, 1.8], inheritVelocity: 0.22,
  lifetime: [1.4, 3.6], size: [0.5, 1.0], sizeOverLife: [[0, 0.5], [0.3, 1.7], [1, 4.2]], drag: 1.5, wind: 0.5, gravity: [0, 0.12, 0],
  color: [0.5, 0.36, 0.22, 0.34], colorOverLife: [[0, [1, 1, 1, 0]], [0.08, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.45]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-25, 25], softDistance: 0.6, noise: { strength: 0.9, frequency: 0.4 },
});
