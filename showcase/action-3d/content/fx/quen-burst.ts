import { file } from "@origingame/engine/author";

// The shards of a broken Quen.
export default file.particles({
  look: { kind: "emissive" },
  duration: 0.1,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 140, cycles: 1, interval: 0 }],
  maxParticles: 140,
  shape: { kind: "sphere", radius: 1.1, surface: true },
  speed: [5, 13],
  drag: 2.6,
  gravity: [0, -3, 0],
  lifetime: [0.5, 1.1],
  size: [0.015, 0.04],
  align: { kind: "velocity", stretch: 0.04 },
  collision: { against: "depth", bounce: 0.5, friction: 0.2 },
  colorOverLife: [[0, [4, 3.2, 1.4, 1]], [0.5, [3, 1.8, 0.4, 1]], [1, [1, 0.3, 0.02, 0]]],
});
