import { file } from "@origingame/engine/author";

const tex = (name: string) => `textures/${name}`;

// The surfaces the village's buildings and roads draw by label: textured lime
// render and ochre walls, dressed coastal stone, clay roof tiles and packed-earth
// roads with normal relief.
export default file.materials({ materials: [
  { name: "render", labels: ["wall", "gable"], weight: 2, tile: [3.2, 3.2], vary: { value: 0.1, warmth: 0.06 },
    surface: { map: tex("village-plaster-diff.jpg"), normalMap: tex("village-plaster-nor.png"), color: [0.82, 0.81, 0.76], roughness: 0.9, grime: 0.6, grimeHeight: 1.3, stains: 0.4 } },
  { name: "ochre", labels: ["wall", "gable"], tile: [3.2, 3.2], vary: { value: 0.08, warmth: 0.05 },
    surface: { map: tex("village-plaster-diff.jpg"), normalMap: tex("village-plaster-nor.png"), color: [0.8, 0.57, 0.36], roughness: 0.9, grime: 0.6, grimeHeight: 1.3, stains: 0.4 } },
  { name: "stone", labels: ["foundation", "plinth", "steps", "quoin", "sill", "lintel", "cornice", "string", "coping"],
    tile: [2.8, 2.8], vary: { value: 0.06, warmth: 0.03 },
    surface: { map: tex("village-stone-diff.jpg"), normalMap: tex("village-stone-nor.png"), color: [0.76, 0.74, 0.7], roughness: 0.88 } },
  { name: "reveal", labels: ["reveal"], tile: [2.8, 2.8],
    surface: { map: tex("village-plaster-diff.jpg"), color: [0.85, 0.82, 0.75], roughness: 0.9 } },
  { name: "plaster", labels: ["interior", "ceiling"], tile: [3.2, 3.2],
    surface: { map: tex("village-plaster-diff.jpg"), color: [0.92, 0.9, 0.86], roughness: 0.93 } },
  { name: "boards", labels: ["floor", "stairs", "terrace"], tile: [2.4, 2.4],
    surface: { map: tex("planks.color.jpg"), normalMap: tex("planks.normal.jpg"), color: [0.78, 0.68, 0.56], normalScale: 0.7, roughness: 0.65 } },
  { name: "tiles", labels: ["roof"], weight: 2, tile: [2.4, 2.4], vary: { value: 0.12, warmth: 0.05 },
    surface: { map: tex("village-roof-diff.jpg"), color: [0.82, 0.44, 0.32], roughness: 0.78 } },
  { name: "slate", labels: ["roof"], tile: [2.4, 2.4], vary: { value: 0.1, warmth: 0.02 },
    surface: { map: tex("coastal-rock-diff.jpg"), color: [0.42, 0.46, 0.52], roughness: 0.7 } },
  { name: "timber", labels: ["eave", "fascia", "canopy"], surface: { color: [0.21, 0.125, 0.075], roughness: 0.75 } },
  { name: "paint", labels: ["frame", "rail"], surface: { color: [0.065, 0.12, 0.115], roughness: 0.55 } },
  // One pane, facing out, seen from both sides: daylight reaches the rooms.
  { name: "glass", labels: ["glass"], surface: { color: [0.14, 0.21, 0.24], opacity: 0.18, roughness: 0.1, doubleSided: true } },
  { name: "door", labels: ["leaf"], vary: { value: 0.2, warmth: 0.1 }, surface: { color: [0.15, 0.075, 0.04], roughness: 0.6 } },
  // The earth map is red clay: cool the linear tint for worn dust and coarser gravel.
  { name: "earth", labels: ["road"], tile: [3.0, 3.0],
    surface: { map: tex("village-road-diff.jpg"), normalMap: tex("village-road-nor.png"), color: [0.36, 0.58, 0.88], normalScale: 1.3, stochastic: 0.65, roughness: 0.92 } },
  { name: "gravel", labels: ["verge"], tile: [4.5, 4.5],
    surface: { map: tex("village-road-diff.jpg"), normalMap: tex("village-road-nor.png"), color: [0.26, 0.43, 0.59], normalScale: 1.8, stochastic: 0.85, roughness: 0.94 } },
] });
