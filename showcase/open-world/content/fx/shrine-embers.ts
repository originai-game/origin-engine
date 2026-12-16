import { file } from "@origingame/engine/author";

// Gentle rising embers drifting above a kindled wayshrine's brazier bowl.
export default file.particles({
  duration: 2.0, looping: true, rate: 10, round: true,
  shape: { kind: "sphere", radius: 0.25 },
  speed: [0.25, 0.65], drag: 0.8, wind: 0.35, gravity: [0, 0.35, 0],
  lifetime: [1.4, 2.4], size: [0.025, 0.06], softDistance: 0.08,
  colorOverLife: [[0, [1, 0.78, 0.35, 0]], [0.2, [1, 0.86, 0.48, 0.88]], [0.8, [1, 0.52, 0.18, 0.45]], [1, [0.9, 0.3, 0.1, 0]]],
});
