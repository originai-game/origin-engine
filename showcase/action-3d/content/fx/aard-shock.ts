import { file } from "@origingame/engine/author";

// The air Aard bends: five fronts, one behind another, that swell as they
// race down the blast.
export default file.particles({
  look: { kind: "distortion", strength: 0.09 },
  duration: 0.2,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 1, cycles: 5, interval: 0.04 }],
  maxParticles: 5,
  shape: { kind: "cone", angleDegrees: 1, radius: 0.01 },
  speed: [13, 16],
  drag: 1.8,
  gravity: [0, 0, 0],
  lifetime: [0.45, 0.55],
  size: [1.9, 2.4],
  sizeOverLife: [[0, 0.3], [1, 3.6]],
  color: [1, 1, 1, 1],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [1, 1, 1, 0.7]], [1, [1, 1, 1, 0]]],
});
