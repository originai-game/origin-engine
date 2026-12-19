import { file } from "@origingame/engine/author";

// Grit Aard throws: chips that arc, strike the flagstones and skip.
export default file.particles({
  look: { kind: "surface", roughness: 0.9 },
  render: { kind: "mesh", mesh: "box" },
  angularVelocity: [-400, 400],
  duration: 0.1,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 120, cycles: 1, interval: 0 }],
  maxParticles: 120,
  shape: { kind: "cone", angleDegrees: 30, radius: 0.3 },
  speed: [7, 20],
  drag: 0.5,
  gravity: [0, -9.8, 0],
  lifetime: [0.9, 1.6],
  size: [0.025, 0.07],
  rotation: [0, 360],
  collision: { against: "depth", bounce: 0.4, friction: 0.4 },
  color: [0.3, 0.27, 0.24, 1],
});
