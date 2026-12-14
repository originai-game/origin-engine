import { file } from "@origingame/engine/author";

export default file.particles({
  duration: 0.12, looping: false, rate: 0, round: true,
  look: { kind: "medium", phase: 0.12 },
  bursts: [{ time: 0, count: 14, cycles: 1, interval: 0 }],
  shape: { kind: "cone", angleDegrees: 65, radius: 0.13 },
  speed: [0.65, 1.6], drag: 2.5, wind: 0.25, gravity: [0, -0.6, 0],
  lifetime: [0.35, 0.55],
  size: [0.08, 0.22], sizeOverLife: [[0, 0.4], [0.28, 1.2], [1, 1.9]],
  softDistance: 0.1,
  colorOverLife: [[0, [0.52, 0.38, 0.21, 0]], [0.12, [0.82, 0.63, 0.39, 0.58]], [1, [0.7, 0.58, 0.4, 0]]],
});
