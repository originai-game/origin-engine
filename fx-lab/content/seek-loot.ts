import { file } from "@origingame/engine/author";

// Gold bursts from a chest and flies to whoever took it: og.vfx.spawn's particleTarget.
export default file.vfx({ duration: 1.6, elements: [
  { life: 0, offset: [0, -1.1, 0], node: { kind: "emitter", asset: {
    duration: 0.1, looping: false, rate: 0, bursts: [{ time: 0, count: 36 }], maxParticles: 40, space: "world",
    shape: { kind: "sphere", radius: 0.15 }, speed: [2.5, 5], gravity: [0, -5, 0], drag: 1.5, lifetime: [0.8, 1.35], seek: 0.35,
    size: [0.07, 0.12], round: true, look: { kind: "emissive" }, color: [6, 3.2, 0.7, 1],
    trail: { lifetime: 0.12, width: 0.5 },
  } } },
] });
