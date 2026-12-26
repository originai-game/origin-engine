import { file } from "@origingame/engine/author";

// One tongue of fire as the cook simulates it: lit for a quarter of a second,
// torn off and burnt out. 48 frames of 1/60 s; `#emission` is the fire alone.
export default file["effect-texture"]({
  mode: "fluid2d", size: 128, frames: 48, columns: 8, grid: 80, steps: 1, dt: 1 / 60, pressure: 24, seed: 31,
  source: [0.5, 0.16, 0.5], radius: 0.13, detail: 1, frequency: 6, inject: 0.28, density: 9, heat: 34,
  buoyancy: 1.15, expansion: 0.25, turbulence: 0.7, vorticity: 11, decay: 1.4, cooling: 3.4, absorption: 4,
  color: [0.1, 0.09, 0.085], emission: [0.11, 0.024, 0.002], light: [-1, 2, 1], ambient: 1, direct: 0, range: 1,
});
