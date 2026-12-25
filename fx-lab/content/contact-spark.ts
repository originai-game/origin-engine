import { file } from "@origingame/engine/author";

// Where the beam lands: +Y is out of the surface.
export default file.vfx({ duration: 0.4, elements: [
  { life: 0.12, node: { kind: "glow", size: { kind: "curve", keys: [[0, 0.5], [1, 0.1]] }, color: [6, 2.4, 0.8, 1] } },
  { life: 0, node: { kind: "emitter", asset: { bursts: [{ time: 0, count: 14 }], rate: 0, duration: 0.05, looping: false, look: { kind: "emissive" }, maxParticles: 64, shape: { kind: "cone", angleDegrees: 50, radius: 0.02 }, speed: [2, 5], lifetime: [0.15, 0.35], size: [0.02, 0.04], gravity: [0, -9, 0], align: { kind: "velocity", stretch: 0.03 }, color: [8, 3.5, 1, 1] } } },
] });
