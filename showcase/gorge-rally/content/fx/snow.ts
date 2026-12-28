import { file, ref } from "@origingame/engine/author";

// Snow a wheel throws: fine powder that streams out behind the car in torn strands (tools/powder.py), thick at the tyre, and sinks back.
export default file.particles({
  look: { kind: "medium", phase: 0.15, thick: 0.35 }, texture: ref("base/fx/powder"), sheet: { columns: 2, rows: 2, mode: { kind: "random" } },
  align: { kind: "velocity", stretch: 0.05 }, maxParticles: 4000, rate: 0, rateOverDistance: 48, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 26, radius: 0.12 }, spread: 16, speed: [1.5, 9], inheritVelocity: 0.12,
  lifetime: [0.4, 1.5], size: [0.22, 0.6], sizeOverLife: [[0, 0.6], [0.15, 1.3], [0.5, 2.1], [1, 3]], gravity: [0, -3.8, 0], drag: 1.9, wind: 0.5,
  color: [0.8, 0.87, 1, 0.7], colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, 1]], [0.3, [1, 1, 1, 0.6]], [0.65, [1, 1, 1, 0.22]], [1, [1, 1, 1, 0]]],
  rotation: [0, 360], angularVelocity: [-30, 30], softDistance: 0.35, noise: { strength: 1.1, frequency: 1.3 },
});
