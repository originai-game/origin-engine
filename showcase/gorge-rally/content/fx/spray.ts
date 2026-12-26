import { file } from "@origingame/engine/author";

// Water thrown by a wheel through the ford: heavy drops in a fan.
export default file.particles({
  look: { kind: "medium", phase: 0.7 }, maxParticles: 700, rate: 60, rateOverDistance: 26, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 38, radius: 0.25 }, speed: [2.2, 6.5], inheritVelocity: 0.55,
  lifetime: [0.45, 1.05], size: [0.05, 0.2], sizeOverLife: [[0, 0.7], [1, 2.4]], drag: 0.7, gravity: [0, -9.8, 0],
  color: [0.82, 0.86, 0.88, 0.5], colorOverLife: [[0, [1, 1, 1, 0.9]], [0.6, [1, 1, 1, 0.6]], [1, [1, 1, 1, 0]]],
  align: { kind: "velocity", stretch: 0.035 }, rotation: [0, 0], softDistance: 0.12,
});
