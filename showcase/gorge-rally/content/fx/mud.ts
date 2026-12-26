import { file } from "@origingame/engine/author";

// Clods off a wheel on soaked ground.
export default file.particles({
  look: { kind: "medium", phase: 0 }, maxParticles: 160, rate: 0, rateOverDistance: 2.6, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 32, radius: 0.12 }, speed: [2, 5], inheritVelocity: 0.4,
  lifetime: [0.5, 1.1], size: [0.02, 0.07], gravity: [0, -9.8, 0], drag: 0.3, rotation: [0, 360],
  color: [0.075, 0.045, 0.025, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.85, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], round: true,
});
