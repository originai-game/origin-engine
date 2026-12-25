import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.4, elements: [
  { life: 0, offset: [0, -0.8, 0], node: { kind: "emitter", asset: {
    look: { kind: "distortion", strength: 0.03 }, duration: 0.9, looping: false, rate: 26, maxParticles: 30,
    shape: { kind: "sphere", radius: 0.4, surface: false }, speed: [0.2, 0.6], gravity: [0, 2.4, 0], lifetime: [0.4, 0.7], size: [0.8, 1.2],
    colorOverLife: [[0, [1, 1, 1, 0]], [0.4, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  } } },
] });
