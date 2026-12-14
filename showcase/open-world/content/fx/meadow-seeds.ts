import { file } from "@origingame/engine/author";

// The expanding wind front picks up the outer seeds later than the inner ones.
export default file.particles({
  duration: 0.12, looping: false, rate: 0, round: true,
  bursts: [{ time: 0, count: 150, cycles: 1, interval: 0 }],
  shape: { kind: "cone", angleDegrees: 8, radius: 5 },
  speed: [1.4, 3.2], drag: 2.4, wind: 0.65, gravity: [0, -1.25, 0],
  lifetime: [1.25, 2.25], size: [0.04, 0.095], softDistance: 0.08,
  colorOverLife: [[0, [1, 0.75, 0.3, 0]], [0.18, [1, 0.88, 0.5, 0.95]], [0.65, [1, 0.97, 0.8, 0.8]], [1, [1, 1, 0.9, 0]]],
});
