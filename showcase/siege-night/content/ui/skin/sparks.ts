import { file, ref } from "@origingame/engine/author";

// What flies off iron and wax struck down on the screen, in the menu's own units.
export default file.particles({
  look: { kind: "emissive" },
  looping: false,
  duration: 0.1,
  rate: 0,
  bursts: [{ time: 0, count: 46 }],
  maxParticles: 46,
  lifetime: [0.35, 0.95],
  shape: { kind: "point" },
  speed: [120, 460],
  spread: 180,
  gravity: [0, -420, 0],
  drag: 1.6,
  size: [3, 9],
  // Within 0..1: the UI draws no brighter, and clamping would turn the orange green.
  colorOverLife: [
    [0, [1, 0.78, 0.4, 1]],
    [0.4, [1, 0.42, 0.1, 0.9]],
    [1, [0.4, 0.06, 0.01, 0]],
  ],
  texture: ref("base/textures/spark"),
});
