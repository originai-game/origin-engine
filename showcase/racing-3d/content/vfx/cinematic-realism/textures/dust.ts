import { file } from '@origingame/engine/author';

// Each puff is a cold impulse. The tyre emitter supplies lift, wind and
// scene lighting; the sheet carries only the rolling density within it.
export default file["effect-texture"]({
  mode: "fluid2d", sheetOnly: true, directions: 4, frames: 256, columns: 16, size: 128,
  grid: 96, steps: 2, dt: 1 / 75, pressure: 16, seed: 29,
  frequency: 10, turbulence: 0.055, range: 1, detail: 1, vorticity: 9,
  source: [0.49, 0.5, 0.51], radius: 0.32, inject: 0, density: 1.3, heat: 0,
  buoyancy: 0, expansion: 0.32, decay: 0.35, cooling: 0, absorption: 0.62,
  color: [0.78, 0.78, 0.78], emission: [0, 0, 0], light: [-1, 2, 1], ambient: 1, direct: 0,
});
