import { file } from "@origingame/engine/author";

// Rising, twinkling motes with short streaks: a reward reads as light
// lifting off, not as debris.
export default file.particles({
  look: { kind: "emissive", exposureWeight: 0.7 },
  bursts: [
    { count: 10, time: 0 },
    { count: 4, time: 0.06 },
  ],
  color: [1, 1, 1, 1],
  colorOverLife: [
    [0, [6, 6, 6, 1]],
    [0.3, [3.5, 3.5, 3.5, 1]],
    [1, [1.5, 1.5, 1.5, 0]],
  ],
  randomColorOverLife: [
    [0, [3, 3, 3, 1]],
    [1, [0.8, 0.8, 0.8, 0]],
  ],
  drag: 2.5,
  duration: 0.1,
  gravity: [0, 2.4, 0],
  lifetime: [0.45, 0.8],
  looping: false,
  maxParticles: 16,
  noise: { strength: 1.2, frequency: 1.5 },
  rate: 0,
  shape: { kind: "sphere", radius: 0.18, surface: false },
  size: [0.04, 0.08],
  sizeOverLife: [[0, 0.2], [0.12, 1.3], [0.3, 0.7], [0.5, 1.1], [0.7, 0.6], [1, 0]],
  speed: [0.6, 1.8],
  spread: 180,
  trail: { lifetime: 0.1, width: 0.7, head: true },
});
