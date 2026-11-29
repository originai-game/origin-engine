import { file } from "@origingame/engine/author";

const grime = { grime: 0.5, grimeColor: [0.05, 0.04, 0.025] as [number, number, number], grimeHeight: 1.4, stains: 0.4 };
export default file.materials({ materials: [
  { name: "render", labels: ["wall", "gable"], weight: 2, vary: { value: 0.1, warmth: 0.06 },
    surface: { ...grime, color: [0.78, 0.72, 0.6], roughness: 0.9 } },
  { name: "ochre", labels: ["wall", "gable"], vary: { value: 0.08, warmth: 0.05 },
    surface: { ...grime, color: [0.74, 0.58, 0.36], roughness: 0.9 } },
  { name: "stone", labels: ["foundation", "plinth", "steps", "quoin", "sill", "lintel", "cornice", "string", "coping"],
    vary: { value: 0.06, warmth: 0.03 }, surface: { ...grime, color: [0.55, 0.53, 0.49], roughness: 0.85 } },
  { name: "reveal", labels: ["reveal"], surface: { color: [0.7, 0.66, 0.58], roughness: 0.9 } },
  { name: "plaster", labels: ["interior", "ceiling"], surface: { color: [0.86, 0.84, 0.8], roughness: 0.95 } },
  { name: "boards", labels: ["floor", "stairs", "terrace"], surface: { color: [0.42, 0.29, 0.18], roughness: 0.7 } },
  { name: "tiles", labels: ["roof"], weight: 2, vary: { value: 0.12, warmth: 0.05 },
    surface: { color: [0.45, 0.18, 0.12], roughness: 0.8 } },
  { name: "slate", labels: ["roof"], vary: { value: 0.1, warmth: 0.02 },
    surface: { color: [0.17, 0.18, 0.2], roughness: 0.7 } },
  { name: "timber", labels: ["eave", "fascia", "canopy"], surface: { color: [0.86, 0.84, 0.78], roughness: 0.6 } },
  { name: "paint", labels: ["frame"], surface: { color: [0.93, 0.92, 0.88], roughness: 0.5 } },
  { name: "glass", labels: ["glass"], surface: { color: [0.03, 0.04, 0.05], roughness: 0.05, metalness: 0.3 } },
  { name: "door", labels: ["leaf"], vary: { value: 0.2, warmth: 0.1 }, surface: { color: [0.2, 0.09, 0.05], roughness: 0.6 } },
] });
