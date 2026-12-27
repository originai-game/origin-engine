import { file } from "@origingame/engine/author";

// Clods off a wheel on soaked ground: wet lumps that arc back, drop and stick.
export default file.particles({
  look: { kind: "surface", roughness: 0.92 }, render: { kind: "mesh", mesh: "tetrahedron" }, maxParticles: 420, rate: 0, rateOverDistance: 11, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 30, radius: 0.12 }, speed: [2.5, 7.5], inheritVelocity: 0.45,
  lifetime: [0.7, 1.6], size: [0.01, 0.042], gravity: [0, -9.8, 0], drag: 0.2, rotation: [0, 360], angularVelocity: [-700, 700],
  color: [0.045, 0.03, 0.018, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.9, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], collision: { against: "depth", bounce: 0.05, friction: 0.9 },
});
