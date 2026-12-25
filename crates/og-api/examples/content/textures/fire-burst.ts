import { file } from "@origingame/engine/author";

// A blast of fire and smoke the cook simulates: `inject` 0 throws all its heat in at once.
// 64 frames of 2 steps of 1/60 s are 2.13 s, the lifetime of the particle that shows it
// (fx/fire-burst.ts). `#emission` of this texture is the fire alone.
export default file["effect-texture"]({
  mode: "fluid2d", size: 160, frames: 64, columns: 8, grid: 96, steps: 2, dt: 1 / 60, pressure: 20, seed: 12,
  source: [0.5, 0.24, 0.5], radius: 0.14, detail: 0.9, frequency: 5, inject: 0, density: 14, heat: 12,
  buoyancy: 0.42, expansion: 0.8, turbulence: 0.15, vorticity: 8, decay: 0.5, cooling: 3, absorption: 5,
  color: [0.12, 0.11, 0.105], emission: [0.1, 0.022, 0.002], light: [-1, 2, 1], ambient: 1, direct: 0,
  range: 1,
});
