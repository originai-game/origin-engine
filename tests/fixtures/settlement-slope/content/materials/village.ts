import { file } from "@origingame/engine/author";

const grime = { grime: 0.5, grimeColor: [0.05, 0.04, 0.025] as [number, number, number], grimeHeight: 1.4, stains: 0.4 };
// The render takes splash-back dirt higher than the stone below it, so a
// dark band gathers over the plinth line, and heavier rain runs.
const walls = { ...grime, grime: 0.65, grimeHeight: 2.1, stains: 0.7 };
// Each textured material: its photo's maps (`og materials make`), drawn
// at `tile` metres, with grime by height and anti-tiling.
const maps = (stem: string) => ({
  map: `textures/${stem}.png`, normalMap: `textures/${stem}-n.png`,
  metalnessMap: `textures/${stem}-mr.png`, aoMap: `textures/${stem}-ao.png`, roughness: 1, stochastic: 1,
});
const occlusion = { strength: 0.5, radius: 3 };
export default file.materials({ materials: [
  { name: "render", labels: ["wall", "gable"], weight: 2, tile: [2, 2], vary: { value: 0.1, warmth: 0.06 },
    generate: { source: "textures/render.source.jpg" },
    brief: "weathered lime render on an old village house, cream, fine trowel marks, hairline cracks, faint patches",
    relief: 0.004, roughnessRange: [0.8, 0.95], occlusion,
    surface: { ...walls, ...maps("render"), color: [1, 0.95, 0.85] } },
  { name: "ochre", labels: ["wall", "gable"], tile: [2, 2], vary: { value: 0.08, warmth: 0.05 },
    surface: { ...walls, ...maps("render"), color: [1, 0.78, 0.5] } },
  { name: "stone", labels: ["foundation", "plinth", "steps", "quoin", "sill", "lintel", "cornice", "string", "coping"],
    tile: [1.6, 1.6], vary: { value: 0.06, warmth: 0.03 },
    generate: { source: "textures/stone.source.jpg" },
    brief: "grey limestone ashlar, tooled faces, worn edges, lichen flecks",
    relief: -0.01, roughnessRange: [0.75, 0.95], occlusion,
    surface: { ...grime, ...maps("stone"), color: [1, 1, 1] } },
  { name: "reveal", labels: ["reveal"], tile: [2, 2],
    surface: { ...maps("render"), color: [0.95, 0.92, 0.85] } },
  { name: "plaster", labels: ["interior", "ceiling"], tile: [2.5, 2.5],
    generate: { source: "textures/plaster.source.jpg" },
    brief: "painted interior lime plaster wall, off-white, soft uneven surface, faint scuffs",
    relief: 0.002, roughnessRange: [0.85, 0.97], occlusion,
    surface: { ...maps("plaster"), color: [1, 1, 1] } },
  { name: "boards", labels: ["floor", "stairs", "terrace"], tile: [1.8, 1.8],
    generate: { source: "textures/boards.source.jpg" },
    brief: "worn oak floorboards seen from above, boards running left to right, nail heads, scuffed varnish",
    // Its top edge is a gap and its bottom a board all along, so the tile
    // made periodic falls from light to dark: levelled under a quarter
    // tile, so a door leaf over a tile's edge stays one tone.
    relief: -0.003, flatten: 0.45, roughnessRange: [0.45, 0.8], occlusion,
    surface: { ...maps("boards"), color: [1, 1, 1] } },
  { name: "tiles", labels: ["roof"], weight: 2, tile: [1.2, 1.2], vary: { value: 0.12, warmth: 0.05 },
    generate: { source: "textures/tiles.source.jpg" },
    brief: "weathered terracotta clay roof tiles seen square on, rows running left to right, overlapping courses, moss in the joints",
    relief: -0.025, roughnessRange: [0.7, 0.9], occlusion,
    surface: { ...maps("tiles"), color: [1, 1, 1] } },
  { name: "slate", labels: ["roof"], tile: [1.2, 1.2], vary: { value: 0.1, warmth: 0.02 },
    generate: { source: "textures/slate.source.jpg" },
    brief: "natural grey-blue roof slates seen square on, rows running left to right, overlapping courses, slight weathering",
    relief: -0.015, roughnessRange: [0.55, 0.8], occlusion,
    surface: { ...maps("slate"), color: [1, 1, 1] } },
  { name: "timber", labels: ["eave", "fascia", "canopy"], tile: [1.8, 1.8],
    generate: { source: "textures/timber.source.jpg" },
    brief: "painted wooden boards, off-white paint, grain showing through, slight flaking",
    relief: -0.002, roughnessRange: [0.45, 0.75], occlusion,
    surface: { ...maps("timber"), color: [1, 1, 1] } },
  { name: "paint", labels: ["frame", "rail"], tile: [1.8, 1.8],
    surface: { ...maps("timber"), color: [1, 1, 1] } },
  // One pane, facing out, seen from both sides: daylight reaches the rooms.
  { name: "glass", labels: ["glass"], surface: { color: [0.82, 0.88, 0.9], opacity: 0.18, roughness: 0.04, doubleSided: true } },
  { name: "door", labels: ["leaf"], tile: [1.8, 1.8], vary: { value: 0.2, warmth: 0.1 },
    surface: { ...maps("boards"), color: [0.55, 0.35, 0.25] } },
  // The roads' strips (content/scatter/roads.ts): a carriageway and its
  // gravel verges.
  { name: "asphalt", labels: ["road"], tile: [4, 4], surface: maps("asphalt") },
  { name: "gravel", labels: ["verge"], tile: [3, 3], surface: maps("gravel") },
] });
