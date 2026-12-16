import { file } from "@origingame/engine/author";

export default file.particles({
  colorOverLife: [
    [0, [0.68, 0.25, 1.0, 0]],
    [0.2, [0.76, 0.32, 1.0, 0.9]],
    [0.8, [0.42, 0.14, 0.85, 0.6]],
    [1, [0.22, 0.08, 0.55, 0]],
  ],
  drag: 1.6,
  gravity: [0.05, 0.65, -0.05],
  lifetime: [1.1, 1.9],
  rate: 16,
  shape: { kind: "sphere", radius: 0.42, surface: true },
  size: [0.08, 0.16],
  sizeOverLife: [
    [0, 0.6],
    [0.4, 1.2],
    [1, 0.2],
  ],
  softDistance: 0.12,
  speed: [0.15, 0.45],
  spread: 140,
});
