import { file } from "@origingame/engine/author";

// The water field carries the wake. A low crown breaks into finer, longer-lived drops.
export default file.vfx({
  duration: 1,
  elements: [{
    node: { kind: "emitter", asset: {
      duration: 0.12, looping: false, rate: 0, round: true,
      bursts: [{ time: 0, count: 96, cycles: 1, interval: 0 }],
      shape: { kind: "cone", angleDegrees: 72, radius: 0.32 },
      align: { kind: "velocity", stretch: 0.045 },
      gravity: [0, -9.8, 0], speed: [2.2, 4.6], drag: 2.4,
      lifetime: [0.23, 0.5], size: [0.045, 0.105], softDistance: 0.09,
      sizeOverLife: [[0, 1], [0.45, 0.7], [1, 0.1]],
      colorOverLife: [[0, [0.38, 0.7, 0.82, 0.7]], [0.35, [0.82, 0.94, 1, 0.8]], [1, [0.8, 0.95, 1, 0]]],
    } },
  }, {
    node: { kind: "emitter", asset: {
      duration: 0.12, looping: false, rate: 0, round: true,
      bursts: [{ time: 0.04, count: 128, cycles: 1, interval: 0 }],
      shape: { kind: "cone", angleDegrees: 46, radius: 0.36 },
      align: { kind: "velocity", stretch: 0.012 },
      gravity: [0, -9.8, 0], speed: [3, 5.5], drag: 1.1,
      lifetime: [0.45, 0.85], size: [0.012, 0.038], softDistance: 0.025,
      colorOverLife: [[0, [0.85, 0.97, 1, 0.9]], [0.65, [0.75, 0.92, 1, 0.75]], [1, [0.7, 0.9, 1, 0]]],
    } },
  }],
});
