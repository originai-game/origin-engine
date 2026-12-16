import { file } from "@origingame/engine/author";

export default file.particles({
  colorOverLife: [
    [0, [1.0, 0.80, 0.90, 0]],
    [0.15, [1.0, 0.74, 0.86, 0.95]],
    [0.85, [0.98, 0.66, 0.80, 0.85]],
    [1, [0.96, 0.60, 0.76, 0]],
  ],
  drag: 1.15,
  gravity: [0.32, -0.52, 0.16],
  lifetime: [3.2, 5.2],
  rate: 32,
  shape: { kind: "sphere", radius: 7.5, surface: false },
  size: [0.08, 0.16],
  sizeOverLife: [
    [0, 0.7],
    [0.5, 1.15],
    [1, 0.6],
  ],
  softDistance: 0.15,
  speed: [0.22, 0.65],
  spread: 130,
});
