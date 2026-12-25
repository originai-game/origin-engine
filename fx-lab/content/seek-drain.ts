import { file } from "@origingame/engine/author";

// Life drawn out of a body into the caster's hand, for as long as the spell holds.
export default file.vfx({ duration: 1.5, elements: [
  { life: 1.1, node: { kind: "emitter", asset: {
    duration: 1.1, looping: false, rate: 60, maxParticles: 80, space: "world",
    shape: { kind: "sphere", radius: 0.5 }, speed: [0.2, 0.9], lifetime: [0.4, 0.9], seek: 0.1,
    noise: { strength: 2, frequency: 1.5 }, size: [0.06, 0.14], round: true, look: { kind: "emissive" }, color: [0.5, 5, 1.6, 1],
    trail: { lifetime: 0.15, width: 0.6 },
  } } },
] });
