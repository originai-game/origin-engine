import { file } from "@origingame/engine/author";

export default file.particles({
  angularVelocity: [-180, 180],
  blend: "alpha",
  bursts: [{ count: 12, cycles: 1, interval: 0, time: 0 }],
  color: [1, 1, 1, 1],
  drag: 1.4,
  duration: 0.05,
  lifetime: [0.16, 0.34],
  looping: false,
  maxParticles: 16,
  rate: 0,
  render: { kind: "mesh", mesh: "tetrahedron" },
  rotation: [0, 360],
  shape: { kind: "sphere", radius: 0.08, surface: false },
  size: [0.06, 0.13],
  sizeOverLife: [[0, 1], [0.5, 0.85], [1, 0]],
  speed: [2.2, 4.4],
  spread: 180,
});
