import { file } from "@origingame/engine/author";

// Dry gravel dust torn up by a wheel: it boils up thick behind the tyre, rolls out into a wall
// as high as the car, stands over the road in the light and thins as the wind takes it.
export default file.particles({
  look: { kind: "medium", phase: 0.35 }, align: { kind: "velocity", stretch: 0.03 }, maxParticles: 3200, rate: 20, rateOverDistance: 21, looping: true, duration: 1,
  shape: { kind: "sphere", radius: 0.16, surface: false }, spread: 62, speed: [1.2, 5.2], inheritVelocity: 0.3,
  lifetime: [2.2, 5.6], size: [0.16, 0.6], sizeOverLife: [[0, 0.8], [0.05, 1.9], [0.2, 3.3], [0.5, 4.8], [1, 6.6]], drag: 2.1, wind: 0.55, gravity: [0, 0.22, 0],
  color: [0.5, 0.46, 0.4, 0.6], colorOverLife: [[0, [1, 1, 1, 0]], [0.015, [1, 1, 1, 1]], [0.18, [1, 1, 1, 0.82]], [0.45, [1, 1, 1, 0.48]], [0.75, [1, 1, 1, 0.16]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-26, 26], softDistance: 0.7, noise: { strength: 1.8, frequency: 0.7 },
});
