import { file, ref } from "@origingame/engine/author";

// Drops off a canopy's lip, a storey above the pavement.
export default file.particles({
  rate: 7, maxParticles: 24, lifetime: [1.02, 1.1], prewarm: true,
  shape: { kind: "box", halfExtents: [0.8, 0.01, 0.02] }, speed: [0, 0], gravity: [0, -9.8, 0],
  size: [0.008, 0.014], align: { kind: "velocity", stretch: 0.014 },
  color: [0.75, 0.82, 0.9, 0.7], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]],
  subEmitters: [{ emitter: ref("base/fx/drip-splash"), trigger: "death", count: 5 }],
});
