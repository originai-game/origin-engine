import { file } from "@origingame/engine/author";

// Snow that a wheel breaks off in lumps: they fly low, tumble and lie where they stop.
export default file.particles({
  look: { kind: "surface", roughness: 0.85, translucency: 0.3 }, render: { kind: "mesh", mesh: "tetrahedron" }, maxParticles: 420, rate: 0, rateOverDistance: 5, looping: true, duration: 1,
  shape: { kind: "cone", angleDegrees: 32, radius: 0.12 }, spread: 14, speed: [1.5, 7.5], inheritVelocity: 0.35,
  lifetime: [0.7, 1.9], size: [0.012, 0.07], gravity: [0, -9.8, 0], drag: 0.25, rotation: [0, 360], angularVelocity: [-700, 700],
  color: [0.76, 0.84, 0.93, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.85, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], collision: { against: "depth", bounce: 0.15, friction: 0.5 },
});
