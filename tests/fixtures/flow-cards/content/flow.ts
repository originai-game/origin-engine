import { file } from "@origingame/engine/author";

export default file["effect-texture"]({
  mode: "fluid2d", directions: 4, frames: 128, columns: 16, size: 128,
  grid: 96, steps: 3, dt: 1 / 60, pressure: 18, seed: 71,
  frequency: 5, turbulence: 0.055, range: 1, detail: 0.85, vorticity: 9,
  source: [0.44, 0.29, 0.51], radius: 0.17, inject: 0.32, density: 18, heat: 12,
  buoyancy: 0.65, expansion: 0.45, decay: 0.7, cooling: 3.7, absorption: 5,
  color: [0.38, 0.36, 0.35], emission: [1, 0.21, 0.018], light: [-1, 2, 1], ambient: 1, direct: 0,
});
