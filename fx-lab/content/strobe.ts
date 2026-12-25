import { file } from "@origingame/engine/author";

// All that DisplaySettings.reduceFlashing calms: a flash, a flickering light, lightning, a shaken camera.
export default file.vfx({ duration: 1.6, events: [{ time: 0.3, name: "impact" }], elements: [
  { at: "impact", life: 0.12, node: { kind: "screen", flash: { kind: "curve", keys: [[0, 0.8], [1, 0]] }, contrast: 0.4 } },
  { at: "impact", node: { kind: "shake", trauma: 0.6 } },
  { at: "impact", life: 1, offset: [0, 1.6, 0], node: { kind: "beam", to: [0, -3.2, 0], width: 0.12, jitter: 0.25, jitterRate: 20, forks: 5, color: [3, 5, 9, 1] } },
  { at: "impact", life: 1, offset: [0, 0, 1], node: { kind: "light", color: [0.5, 0.7, 1], distance: 9, intensity: { kind: "curve", keys: [[0, 30], [0.14, 0], [0.28, 26], [0.42, 0], [0.56, 24], [0.7, 0], [0.84, 20], [1, 0]] } } },
] });
