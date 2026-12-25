import { file } from "@origingame/engine/author";

// Fireflies over grass: each wanders, and lights up twice before it goes.
export default file.vfx({
  duration: 6, looping: true,
  elements: [{ life: 6, offset: [0, -0.6, 0], node: { kind: "emitter", asset: {
    look: { kind: "emissive" }, prewarm: true, rate: 5, maxParticles: 40, shape: { kind: "box", halfExtents: [2.2, 0.6, 1.2] }, speed: [0, 0], gravity: [0, 0, 0], drag: 1.5,
    lifetime: [4, 6], size: [0.05, 0.08], field: { kind: "curl", strength: 0.8, frequency: 0.6, scroll: 0.15 }, color: [2.2, 3, 0.5, 1],
    colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [0.3, [1, 1, 1, 0.05]], [0.5, [1, 1, 1, 0.05]], [0.62, [1, 1, 1, 1]], [0.8, [1, 1, 1, 0]], [1, [1, 1, 1, 0]]],
  } } }],
});
