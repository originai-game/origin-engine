import { file } from "@origingame/engine/author";

// Night-magnitude electric spark & plasma burst for neutralized recon drones.
export default file.particles({
  colorOverLife: [
    [0, [0.004, 0.0016, 0.0004, 1.0]],
    [0.35, [0.0025, 0.0008, 0.0003, 0.9]],
    [0.7, [0.0005, 0.0022, 0.0028, 0.65]],
    [1, [0.0002, 0.001, 0.0014, 0]],
  ],
  drag: 1.6,
  gravity: [0, -3.5, 0],
  lifetime: [0.45, 0.85],
  rate: 72,
  shape: { kind: "sphere", radius: 0.35, surface: true },
  size: [0.1, 0.22],
  sizeOverLife: [
    [0, 1.0],
    [0.4, 1.2],
    [1, 0.1],
  ],
  softDistance: 0.12,
  speed: [2.2, 4.6],
  spread: 180,
});
