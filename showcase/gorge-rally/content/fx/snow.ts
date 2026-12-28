import { file } from "@origingame/engine/author";

// Wet snow a wheel throws: a white plume that hangs a moment and falls out of the air.
export default file.particles({
  look: { kind: "medium", phase: 0.15, thick: 1 }, maxParticles: 2900, rate: 0, rateOverDistance: 34, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 34, radius: 0.14 }, spread: 20, speed: [2, 9], inheritVelocity: 0.35,
  lifetime: [0.7, 2.4], size: [0.12, 0.55], sizeOverLife: [[0, 0.7], [0.15, 2], [1, 4.8]], gravity: [0, -3.4, 0], drag: 1.6, wind: 0.5,
  color: [0.8, 0.87, 1, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.03, [1, 1, 1, 1]], [0.45, [1, 1, 1, 0.75]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-60, 60], softDistance: 0.3, noise: { strength: 0.8, frequency: 0.8 },
});
