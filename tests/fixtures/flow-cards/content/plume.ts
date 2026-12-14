import { file, ref } from "@origingame/engine/author";

const card = {
  maxParticles: 1, duration: 0.05, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }],
  shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], lifetime: [1.6, 1.6], size: [3.5, 3.5],
  softDistance: 0.28, align: { kind: "upright", axis: [0, 1, 0] },
  sheet: { columns: 16, rows: 8, directions: 4, mode: { kind: "life" }, blend: true },
  colorOverLife: [[0, [1, 1, 1, 1]], [0.7, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
} as const;

export default file.vfx({
  duration: 2,
  elements: [
    { offset: [0, 1.22, 0], node: { kind: "emitter", asset: {
      ...card, texture: ref("base/flow#emission"), look: { kind: "emissive", opacity: 0.3 }, color: [8, 5, 3, 1],
    } } },
    { at: 0.04, offset: [0, 1.22, -0.16], node: { kind: "emitter", asset: {
      ...card, texture: ref("base/flow"), look: { kind: "medium" },
    } } },
    { at: 0.13, offset: [0.28, 0.96, 0.21], node: { kind: "emitter", asset: {
      ...card, size: [2.6, 2.6], texture: ref("base/flow"), look: { kind: "medium" }, color: [0.8, 0.8, 0.8, 0.52],
    } } },
    { offset: [0, 0.34, 0], node: { kind: "emitter", asset: {
      maxParticles: 18, duration: 0.05, looping: false, rate: 0, bursts: [{ time: 0, count: 18 }],
      shape: { kind: "cone", angleDegrees: 65, radius: 0.14 }, lifetime: [1.4, 1.9], speed: [2, 5],
      gravity: [0, -9.8, 0], size: [0.055, 0.15], rotation: [0, 360], angularVelocity: [-480, 480],
      render: { kind: "mesh", mesh: "tetrahedron" }, look: { kind: "surface" },
      collision: { against: "colliders", bounce: 0.4, friction: 0.5 }, color: [0.27, 0.18, 0.12, 1],
    } } },
    { life: 1.2, offset: [0, 0.72, 0], node: { kind: "light", color: [1, 0.28, 0.05], distance: 5,
      intensity: { kind: "curve", keys: [[0, 0], [0.1, 9], [0.3, 4], [1, 0]] },
    } },
  ],
});
