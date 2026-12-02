import { file } from "@origingame/engine/author";

export default file.particles({
  angularVelocity: [-120, 120],
  blend: "alpha",
  bursts: [{ count: 10, cycles: 1, interval: 0, time: 0 }],
  color: [1, 1, 1, 1],
  drag: 0.8,
  duration: 0.05,
  gravity: [0, 1.4, 0],
  lifetime: [0.28, 0.52],
  looping: false,
  maxParticles: 12,
  rate: 0,
  render: { kind: "mesh", mesh: "box" },
  rotation: [0, 360],
  shape: { kind: "sphere", radius: 0.14, surface: false },
  size: [0.055, 0.105],
  sizeOverLife: [[0, 0.25], [0.2, 1], [0.7, 0.9], [1, 0]],
  speed: [0.9, 2.0],
  spread: 180,
});
