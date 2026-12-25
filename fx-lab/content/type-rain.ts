import { file, ref } from "@origingame/engine/author";

// Rain that ends where it lands and splashes there.
export default file.vfx({ duration: 2, looping: true, elements: [
  { life: 2, offset: [0, 4, 0], node: { kind: "emitter", asset: { look: { kind: "medium" }, rate: 320, prewarm: true, maxParticles: 520, shape: { kind: "box", halfExtents: [1.8, 0.4, 1.3] }, speed: [0, 0], gravity: [0.6, -14, 0], lifetime: [1.4, 1.6], size: [0.02, 0.028], align: { kind: "velocity", stretch: 0.05 },
    color: [0.85, 0.92, 1, 0.8], collision: { against: "depth", die: true }, subEmitters: [{ trigger: "death", emitter: ref("base/type-rain-drop"), count: 5 }] } } },
] });
