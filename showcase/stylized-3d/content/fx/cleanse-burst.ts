import { file } from "@origingame/engine/author";

export default file.particles({
  colorOverLife: [
    [0, [1.0, 0.94, 0.72, 1.0]],
    [0.25, [1.0, 0.72, 0.86, 0.95]],
    [0.75, [1.0, 0.84, 0.52, 0.75]],
    [1, [1.0, 0.9, 0.95, 0]],
  ],
  drag: 1.8,
  gravity: [0, 0.4, 0],
  lifetime: [0.9, 1.7],
  rate: 48,
  shape: { kind: "sphere", radius: 0.5, surface: true },
  size: [0.1, 0.22],
  sizeOverLife: [
    [0, 0.8],
    [0.3, 1.35],
    [1, 0.15],
  ],
  softDistance: 0.15,
  speed: [1.2, 2.8],
  spread: 180,
});
