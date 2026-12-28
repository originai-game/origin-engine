import { file } from "@origingame/engine/author";

// The surfaces the buildings' and district's labels resolve to, each as it is
// after some years outside: `grime` gathers up from the ground, `stains` run
// where water does. A `map` (a picture under assets/) with `brief` and `tile`
// gives one its pattern: `og brief materials` writes the request for each.
const grimeColor: [number, number, number] = [0.07, 0.06, 0.045];
export default file.materials({ materials: [
  { name: "plaster", labels: ["wall", "reveal", "interior", "foundation", "steps", "ceiling", "floor"], surface: { color: [0.62, 0.55, 0.44], roughness: 0.92, grime: 0.6, grimeHeight: 0.9, grimeColor, stains: 0.45 } },
  { name: "glass", labels: ["glass"], surface: { color: [0.36, 0.51, 0.58], opacity: 0.55, roughness: 0.08, doubleSided: true } },
  { name: "timber", labels: ["frame", "leaf", "eave", "fascia", "gable"], surface: { color: [0.14, 0.072, 0.035], roughness: 0.7 } },
  { name: "tiles", labels: ["roof"], tile: [2, 2.8], vary: { value: 0.14, warmth: 0.06 },
    brief: "Eight rows of eight overlapping clay pantiles, monochrome, ridges running vertically, seamless",
    surface: { map: "textures/pantiles.png", color: [0.52, 0.17, 0.085], roughness: 0.8, stains: 0.6 } },
  { name: "stone", labels: ["pavement", "kerb", "sill", "lintel", "plinth"], surface: { color: [0.36, 0.35, 0.32], roughness: 0.9, stains: 0.5 } },
  { name: "yard", labels: ["ground"], surface: { color: [0.19, 0.16, 0.1], roughness: 0.95 } },
  { name: "asphalt", labels: ["road"], surface: { color: [0.06, 0.06, 0.063], roughness: 0.95, stains: 0.35 } },
] });
