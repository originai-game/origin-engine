import { file } from "@origingame/engine/author";

export default file.particles({
  colorOverLife: [
    [0, [1.0, 0.78, 0.88, 0]],
    [0.15, [1.0, 0.72, 0.84, 0.95]],
    [0.85, [0.98, 0.64, 0.78, 0.85]],
    [1, [0.96, 0.58, 0.74, 0]],
  ],
  drag: 1.2,
  gravity: [0.35, -0.55, 0.15],
  lifetime: [2.8, 4.6],
  rate: 36,
  shape: { kind: "sphere", radius: 6.0, surface: false },
  size: [0.08, 0.16],
  sizeOverLife: [
    [0, 0.7],
    [0.5, 1.15],
    [1, 0.6],
  ],
  softDistance: 0.15,
  speed: [0.25, 0.7],
  spread: 120,
});
