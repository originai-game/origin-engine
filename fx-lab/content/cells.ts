import { file } from "@origingame/engine/author";

export default file["effect-texture"]({ mode: "worley", size: 256, frames: 1, columns: 1, grid: 8, steps: 1, dt: 0.05, pressure: 1, seed: 5, frequency: 5, range: 0.7,
  turbulence: 0, source: [0.5, 0.5, 0.5], detail: 0, vorticity: 0, radius: 0.3, inject: 0, density: 1, heat: 0, buoyancy: 0, expansion: 0, decay: 0, cooling: 0,
  absorption: 1, color: [1, 1, 1], emission: [0, 0, 0], light: [0, 1, 0], ambient: 1, direct: 0, sheetOnly: true });
