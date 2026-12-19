import { file } from "@origingame/engine/author";

// Gold flecks that lift off Quen's shell.
export default file.particles({
  look: { kind: "emissive" },
  duration: 2,
  looping: true,
  rate: 26,
  maxParticles: 60,
  shape: { kind: "sphere", radius: 1.15, surface: true },
  speed: [0.05, 0.3],
  gravity: [0, 0.5, 0],
  lifetime: [0.8, 1.6],
  size: [0.012, 0.03],
  noise: { frequency: 1.2, scroll: 0.4, strength: 0.4 },
  colorOverLife: [[0, [3, 2.2, 0.7, 0]], [0.2, [3, 2.2, 0.7, 1]], [1, [1.6, 0.8, 0.1, 0]]],
});
