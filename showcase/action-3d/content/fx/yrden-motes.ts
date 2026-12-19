import { file } from "@origingame/engine/author";

// Motes that rise through Yrden's circle and wind about its middle.
export default file.particles({
  look: { kind: "emissive" },
  duration: 2,
  looping: true,
  rate: 60,
  maxParticles: 180,
  shape: { kind: "box", halfExtents: [1.9, 0.02, 1.9] },
  speed: [0.1, 0.4],
  gravity: [0, 0.9, 0],
  lifetime: [1.4, 2.6],
  size: [0.012, 0.035],
  noise: { frequency: 0.9, scroll: 0.3, strength: 0.5 },
  attractors: [{ position: [0, 1.4, 0], strength: 0.6, radius: 4, swirl: 1.6 }],
  colorOverLife: [[0, [2, 0.7, 4, 0]], [0.15, [2.4, 0.9, 4.6, 1]], [1, [0.8, 0.2, 2, 0]]],
});
