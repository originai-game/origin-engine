import { file } from "@origingame/engine/author";

// Snow a wheel throws: a low veil of fine powder that streams out behind the car, thick at the tyre, and sinks back.
export default file.particles({
  look: { kind: "medium", phase: 0.15, thick: 1 }, align: { kind: "velocity", stretch: 0.035 }, maxParticles: 6000, rate: 0, rateOverDistance: 105, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 26, radius: 0.12 }, spread: 16, speed: [2, 9.5], inheritVelocity: 0.12,
  lifetime: [0.35, 1.5], size: [0.025, 0.24], sizeOverLife: [[0, 0.7], [0.15, 1.9], [0.5, 3.4], [1, 4.6]], gravity: [0, -3.8, 0], drag: 1.9, wind: 0.5,
  color: [0.8, 0.87, 1, 0.5], colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, 1]], [0.3, [1, 1, 1, 0.55]], [0.65, [1, 1, 1, 0.2]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-40, 40], softDistance: 0.35, noise: { strength: 1.1, frequency: 1.3 },
});
