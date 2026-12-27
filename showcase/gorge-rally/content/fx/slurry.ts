import { file } from "@origingame/engine/author";

// Mud a wheel flings off its tread: brown sheets that tear into strings and fall back.
export default file.particles({
  look: { kind: "medium", phase: 0.2 }, align: { kind: "velocity", stretch: 0.045 }, maxParticles: 2600, rate: 0, rateOverDistance: 110, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 30, radius: 0.12 }, speed: [2.5, 8.5], inheritVelocity: 0.35,
  lifetime: [0.4, 0.95], size: [0.012, 0.085], sizeOverLife: [[0, 0.5], [0.35, 1.3], [1, 1.8]], gravity: [0, -9.8, 0], drag: 0.6, rotation: [0, 360], softDistance: 0.04,
  color: [0.07, 0.052, 0.036, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [1, 1, 1, 0.85]], [1, [1, 1, 1, 0]]],
});
