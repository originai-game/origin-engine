import { file } from "@origingame/engine/author";

// A wood fire that goes on burning, which the cook simulates: heat and fuel fed in without end (`inject`), and the
// `draught` the fire draws in and up past itself, which pulls the flames out into tongues; without it they roll up into
// a cloud, as a blast's do (textures/fire-burst.ts). 64 frames of 2 steps of 1/60 s are 2.13 s, the lifetime of the
// particle that shows it (fx/campfire.ts, fx/torch.ts); the fire stands whole from a third of the way in.
export default file["effect-texture"]({
  mode: "fluid2d", size: 128, frames: 64, columns: 8, grid: 96, steps: 2, dt: 1 / 60, pressure: 20, seed: 5,
  source: [0.5, 0.08, 0.5], radius: 0.17, detail: 1, frequency: 4, inject: 9, density: 14, heat: 40,
  buoyancy: 1.2, expansion: 0, draught: 2.5, turbulence: 3, vorticity: 2, decay: 4, cooling: 8, absorption: 8,
  color: [0.1, 0.09, 0.08], emission: [1, 0.3, 0.032], light: [-1, 2, 1], ambient: 1, direct: 0, range: 1,
});
