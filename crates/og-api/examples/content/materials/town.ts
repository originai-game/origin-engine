import { file } from "@origingame/engine/author";

// The surfaces the buildings' labels resolve to, each as it is after some
// years outside: `grime` gathers up from the ground, `stains` run where water
// does. Plaster on a `wall` needs only its colour: it comes rough, damp at the
// foot and run with rain under its sills and eaves. Several materials with one label are a choice: each building draws one
// by weight, and `vary` sets its tone apart from the next. A `map` (a picture
// under assets/) with `brief` and `tile` gives one its pattern: `og brief
// materials` writes the request for each.
type Rgb = [number, number, number];
const grimeColor: Rgb = [0.07, 0.06, 0.045];
const plaster = (name: string, color: Rgb, weight: number) => ({
  name, weight, labels: ["wall", "reveal"], surface: { color, roughness: 0.92 },
});
const tiles = (name: string, color: Rgb, weight: number) => ({
  name, weight, labels: ["roof"], tile: [2, 2.8] as [number, number], vary: { value: 0.14, warmth: 0.06 },
  surface: { map: "textures/pantiles.png", color, roughness: 0.8, stains: 0.6 },
});
const wood = (name: string, color: Rgb) => ({ name, labels: ["frame", "leaf", "eave", "fascia", "gable"], surface: { color, roughness: 0.7, stains: 0.3 } });
export default file.materials({ materials: [
  plaster("lime", [0.66, 0.62, 0.54], 3), plaster("ochre", [0.56, 0.4, 0.22], 2), plaster("rose", [0.5, 0.3, 0.23], 1), plaster("grey", [0.4, 0.4, 0.37], 1),
  tiles("red-tiles", [0.46, 0.15, 0.075], 3), tiles("brown-tiles", [0.26, 0.13, 0.08], 2), tiles("slates", [0.13, 0.14, 0.16], 1),
  wood("oak", [0.14, 0.072, 0.035]), wood("green-paint", [0.06, 0.12, 0.085]), wood("white-paint", [0.6, 0.58, 0.52]),
  { name: "inside", labels: ["interior", "ceiling", "floor"], surface: { color: [0.55, 0.51, 0.44], roughness: 0.95 } },
  { name: "glass", labels: ["glass"], surface: { color: [0.36, 0.51, 0.58], opacity: 0.55, roughness: 0.08, doubleSided: true } },
  { name: "stone", labels: ["sill", "lintel", "plinth", "foundation", "steps", "stone", "break", "mortar"], surface: { color: [0.3, 0.29, 0.26], roughness: 0.9, grime: 0.5, grimeHeight: 0.5, grimeColor, stains: 0.5 } },
] });
