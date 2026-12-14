import { file } from "@origingame/engine/author";

// Buoyancy supplies the disturbance field. Only the airborne spray is a particle effect.
export default file.vfx({
  duration: 0.55,
  elements: [{
    offset: [0, 0.05, 0],
    node: { kind: "emitter", asset: {
      duration: 0.1, looping: false, rate: 0, round: true,
      bursts: [{ time: 0, count: 36, cycles: 1, interval: 0 }],
      shape: { kind: "cone", angleDegrees: 65, radius: 0.18 },
      align: { kind: "velocity", stretch: 0.025 },
      gravity: [0, -9.8, 0], speed: [1.4, 3.2], drag: 1.2,
      lifetime: [0.18, 0.45], size: [0.026, 0.067], softDistance: 0.03,
      sizeOverLife: [[0, 1.2], [0.4, 0.85], [1, 0.3]],
      colorOverLife: [[0, [0.72, 0.9, 1, 0.95]], [0.45, [0.9, 0.98, 1, 0.8]], [1, [0.85, 0.96, 1, 0]]],
    } },
  }],
});
