import { file } from "@origingame/engine/author";

// The surfaces of base/districts/street: what the ground labels wear (`road`,
// `pavement`, `kerb`, `ground`) and, for the houses, several materials to one
// label, of which each building draws its own by `weight`. `vary` sets a
// material's tone apart from house to house. Plaster on a `wall` needs only
// its colour: it comes rough, damp at the foot and run with rain.
type Rgb = [number, number, number];
const grimeColor: Rgb = [0.06, 0.055, 0.045];
const plain = (name: string, labels: string[], color: Rgb, roughness: number, stains = 0) => ({ name, labels, surface: { color, roughness, stains } });
const paving = (name: string, label: string, color: Rgb, tile: number) => ({
  name, labels: [label], tile: [tile, tile] as [number, number],
  surface: { map: "textures/setts.png", normalMap: "textures/setts-normal.png", color, roughness: 0.88 },
});
const plaster = (name: string, color: Rgb) => ({
  name, labels: ["wall", "reveal"], surface: { color, roughness: 0.9 },
});
const roof = (name: string, color: Rgb) => ({
  name, labels: ["roof"], tile: [2, 2.8] as [number, number], vary: { value: 0.12, warmth: 0.05 },
  surface: { map: "textures/pantiles.png", color, roughness: 0.75, stains: 0.5 },
});
export default file.materials({ materials: [
  // One picture of laid stones, by its `tile`: setts of 30 cm, flags of 60.
  paving("setts", "road", [0.17, 0.165, 0.16], 1.2), paving("flags", "pavement", [0.42, 0.4, 0.36], 2.4),
  plain("granite", ["kerb"], [0.42, 0.41, 0.39], 0.8, 0.3), plain("yard", ["ground"], [0.17, 0.15, 0.11], 0.95),
  plaster("cream", [0.68, 0.59, 0.42]), plaster("brick-red", [0.38, 0.15, 0.1]), plaster("sage", [0.36, 0.42, 0.32]), plaster("blue-grey", [0.34, 0.41, 0.47]), plaster("ochre", [0.6, 0.4, 0.17]), plaster("rose", [0.6, 0.36, 0.3]), plaster("stone-grey", [0.46, 0.44, 0.4]),
  roof("red-tiles", [0.42, 0.13, 0.065]), roof("brown-tiles", [0.24, 0.13, 0.085]), roof("slates", [0.12, 0.13, 0.155]),
  plain("white-paint", ["frame", "eave", "fascia", "gable"], [0.62, 0.6, 0.55], 0.6), plain("dark-paint", ["frame", "eave", "fascia", "gable"], [0.05, 0.06, 0.055], 0.5),
  plain("green-door", ["leaf"], [0.03, 0.09, 0.06], 0.4), plain("red-door", ["leaf"], [0.2, 0.025, 0.02], 0.4),
  { name: "glass", labels: ["glass"], surface: { color: [0.36, 0.51, 0.58], opacity: 0.55, roughness: 0.08, doubleSided: true } },
  { name: "dressed-stone", labels: ["sill", "lintel", "canopy", "plinth", "band", "cornice", "quoin", "foundation", "steps", "stone", "break", "mortar"], vary: { value: 0.06 },
    surface: { color: [0.52, 0.48, 0.4], roughness: 0.85, grime: 0.4, grimeHeight: 0.8, grimeColor, stains: 0.35 } },
  plain("inside", ["interior", "ceiling", "floor"], [0.4, 0.36, 0.3], 0.95),
] });
