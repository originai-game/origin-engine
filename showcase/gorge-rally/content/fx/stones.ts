import { file } from "@origingame/engine/author";

// Gravel shot off a driven wheel: it flies back, bounces and lies still.
export default file.particles({
  look: { kind: "surface", roughness: 0.95 }, render: { kind: "mesh", mesh: "tetrahedron" }, maxParticles: 260, rate: 30, rateOverDistance: 2.4, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 24, radius: 0.1 }, speed: [2.5, 8], inheritVelocity: 0.45,
  lifetime: [0.5, 1.2], size: [0.012, 0.045], gravity: [0, -9.8, 0], drag: 0.15, rotation: [0, 360], angularVelocity: [-900, 900],
  color: [0.26, 0.25, 0.23, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.9, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], collision: { against: "depth", bounce: 0.35 },
});
