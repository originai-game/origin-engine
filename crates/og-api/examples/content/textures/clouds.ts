import { file } from "@origingame/engine/author";

// A tiling noise flipbook: three 32 px frames of the shared fBm kernel,
// travelling through the volume between frames, in a two-column sheet.
export default file["effect-texture"]({
  mode: "noise", size: 32, frames: 3, columns: 2, grid: 8, steps: 2, dt: 0.025,
  pressure: 7, seed: 17, frequency: 2.5, range: 1.5, turbulence: 0.2,
  source: [0.5, 0.3, 0.5], detail: 0.25, vorticity: 0.4, radius: 0.15,
  inject: 0.2, density: 0.7, heat: 0.8, buoyancy: 0.3, expansion: 0.4,
  decay: 0.6, cooling: 0.9, absorption: 1.5, color: [0.8, 0.85, 0.9],
  emission: [0, 0, 0], light: [-1, 2, 3], ambient: 0.3, direct: 0.7,
});
