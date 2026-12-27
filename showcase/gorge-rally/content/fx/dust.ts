import { file } from "@origingame/engine/author";

// Dry gravel dust torn up by a wheel: thrown back low and thick, then it swells, hangs
// in the light and drifts off with the wind.
export default file.particles({
  look: { kind: "medium", phase: 0.45 }, maxParticles: 1100, rate: 14, rateOverDistance: 4.2, looping: true, duration: 1,
  shape: { kind: "sphere", radius: 0.2, surface: false }, spread: 50, speed: [0.6, 2.4], inheritVelocity: 0.5,
  lifetime: [2.6, 6.5], size: [0.55, 1.1], sizeOverLife: [[0, 0.9], [0.06, 2.2], [0.4, 4.4], [1, 6.8]], drag: 1.7, wind: 0.6, gravity: [0, 0.1, 0],
  color: [0.62, 0.585, 0.53, 0.72], colorOverLife: [[0, [1, 1, 1, 0]], [0.02, [1, 1, 1, 1]], [0.3, [1, 1, 1, 0.55]], [0.65, [1, 1, 1, 0.22]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-18, 18], softDistance: 0.9, noise: { strength: 1.1, frequency: 0.35 },
});
