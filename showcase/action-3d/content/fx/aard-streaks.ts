import { file } from "@origingame/engine/author";

// Aard's force made visible: pale streaks that outrun the dust.
export default file.particles({
  look: { kind: "emissive" },
  duration: 0.1,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 150, cycles: 1, interval: 0 }],
  maxParticles: 150,
  shape: { kind: "cone", angleDegrees: 26, radius: 0.15 },
  speed: [18, 38],
  drag: 4,
  gravity: [0, 0, 0],
  lifetime: [0.2, 0.46],
  size: [0.02, 0.045],
  align: { kind: "velocity", stretch: 0.05 },
  colorOverLife: [[0, [3, 3.8, 5, 1]], [1, [0.4, 0.7, 1.4, 0]]],
});
