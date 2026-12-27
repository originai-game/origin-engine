import { file } from "@origingame/engine/author";

// Smoke and stone dust: one rolling billow, 64 frames, its grey left to the emitter.
export default file["effect-texture"]({
  mode: "fluid2d", size: 128, frames: 64, columns: 8, grid: 80, steps: 2, dt: 1 / 60, pressure: 24, seed: 8,
  source: [0.5, 0.42, 0.5], radius: 0.17, detail: 1, frequency: 5, inject: 0, density: 13, heat: 5,
  buoyancy: 0.16, expansion: 0.9, turbulence: 0.4, vorticity: 9, decay: 0.35, cooling: 1.6, absorption: 5,
  color: [0.8, 0.8, 0.8], emission: [0, 0, 0], light: [-1, 2, 1], ambient: 0.75, direct: 0.5, range: 1, sheetOnly: true,
});
