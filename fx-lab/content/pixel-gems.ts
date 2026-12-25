import { file, ref } from "@origingame/engine/author";

// Pixel art drifting slower than a pixel a frame: each gem keeps its drawing as it goes.
export default file.vfx({
  duration: 6, looping: true,
  elements: [{ life: 6, node: { kind: "emitter", asset: {
    look: { kind: "emissive", opacity: 1 }, texture: ref("base/px/gem"), render: { kind: "sprite", layer: 1 }, rate: 6, prewarm: true, maxParticles: 40,
    shape: { kind: "box", halfExtents: [3, 1.6, 0] }, speed: [0.1, 0.35], spread: 180, gravity: [0, 0.06, 0], lifetime: [4, 6], size: [0.35, 0.35], color: [1, 1, 1, 1], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]],
  } } }],
});
