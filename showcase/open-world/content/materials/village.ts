import { file } from "@origingame/engine/author";

// The surfaces the village's buildings and roads draw by label: lime render
// and ochre walls, limestone dressings, slate and tile roofs, oak floors.
export default file.materials({ materials: [
  { name: "render", labels: ["wall", "gable"], weight: 2, vary: { value: 0.1, warmth: 0.06 },
    surface: { color: [0.86, 0.82, 0.72], roughness: 0.9 } },
  { name: "ochre", labels: ["wall", "gable"], vary: { value: 0.08, warmth: 0.05 },
    surface: { color: [0.84, 0.66, 0.42], roughness: 0.9 } },
  { name: "stone", labels: ["foundation", "plinth", "steps", "quoin", "sill", "lintel", "cornice", "string", "coping"],
    vary: { value: 0.06, warmth: 0.03 }, surface: { color: [0.6, 0.59, 0.56], roughness: 0.88 } },
  { name: "reveal", labels: ["reveal"], surface: { color: [0.8, 0.77, 0.7], roughness: 0.9 } },
  { name: "plaster", labels: ["interior", "ceiling"], surface: { color: [0.88, 0.86, 0.82], roughness: 0.93 } },
  { name: "boards", labels: ["floor", "stairs", "terrace"], surface: { color: [0.5, 0.36, 0.24], roughness: 0.65 } },
  { name: "tiles", labels: ["roof"], weight: 2, vary: { value: 0.12, warmth: 0.05 },
    surface: { color: [0.52, 0.24, 0.16], roughness: 0.8 } },
  { name: "slate", labels: ["roof"], vary: { value: 0.1, warmth: 0.02 },
    surface: { color: [0.26, 0.29, 0.33], roughness: 0.7 } },
  { name: "timber", labels: ["eave", "fascia", "canopy"], surface: { color: [0.86, 0.84, 0.78], roughness: 0.6 } },
  { name: "paint", labels: ["frame", "rail"], surface: { color: [0.9, 0.89, 0.85], roughness: 0.55 } },
  // One pane, facing out, seen from both sides: daylight reaches the rooms.
  { name: "glass", labels: ["glass"], surface: { color: [0.82, 0.88, 0.9], opacity: 0.18, roughness: 0.04, doubleSided: true } },
  { name: "door", labels: ["leaf"], vary: { value: 0.2, warmth: 0.1 }, surface: { color: [0.4, 0.25, 0.17], roughness: 0.6 } },
  // The roads' strips (content/scatter/roads.ts): a packed-earth carriageway and its gravel verges.
  { name: "earth", labels: ["road"], surface: { color: [0.36, 0.3, 0.23], roughness: 0.97 } },
  { name: "gravel", labels: ["verge"], surface: { color: [0.52, 0.5, 0.46], roughness: 0.95 } },
] });
