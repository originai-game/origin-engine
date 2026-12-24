import { file, ref } from "@origingame/engine/author";

// Embers off the gate, in the menu's own units: they rise through the box they are given.
export default file.particles({
  look: { kind: "emissive" },
  looping: true,
  duration: 4,
  prewarm: true,
  rate: 14,
  maxParticles: 64,
  lifetime: [2.4, 5],
  shape: { kind: "box", halfExtents: [1, 1, 0] },
  speed: [4, 18],
  spread: 180,
  gravity: [6, 22, 0],
  drag: 0.4,
  size: [3, 8],
  // Within 0..1: the UI draws no brighter, and clamping would turn the orange green.
  colorOverLife: [
    [0, [1, 0.42, 0.1, 0]],
    [0.15, [1, 0.4, 0.08, 1]],
    [0.7, [0.85, 0.2, 0.03, 0.8]],
    [1, [0.4, 0.06, 0.01, 0]],
  ],
  texture: ref("base/textures/spark"),
});
