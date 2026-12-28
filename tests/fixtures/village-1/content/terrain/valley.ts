import { file, ref } from "@origingame/engine/author";
import { COLUMNS, GARDENS, HOLDINGS, LOTS, PATHS, SIZE, edges, gardenPoint, height, lotPoint } from "../../lib/land.ts";

// A mountain village's valley, 640 m across: lib/land.ts lays it out by hand
// (stream, shelf, terraced fields, house lots), and the stages wear it, let the
// water find its bed, lay the lanes and the bridge, and put each surface where
// slope, water and use put it.
const heights: number[] = [];
for (let j = 0; j < COLUMNS; j++) for (let i = 0; i < COLUMNS; i++) heights.push(Math.round(height(i - SIZE / 2, j - SIZE / 2) * 1000) / 1000);

const yards = LOTS.map((lot) => {
  const at = (s: number, o: number) => { const p = lotPoint(lot, s, o); return { x: p.x, y: p.z }; };
  const w = lot.w / 2 + 0.7;
  return { kind: "polygon" as const, points: [at(-w, lot.yard - 0.6), at(w, lot.yard - 0.6), at(w, -lot.d - 0.6), at(-w, -lot.d - 0.6)] };
});

const { east, west } = edges(), HALF = SIZE / 2;
const beds = GARDENS.map((g) => ({ kind: "polygon" as const, points: ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([u, v]) => { const p = gardenPoint(g, u * (g.w / 2 - 0.3), v * (g.d / 2 - 0.3)); return { x: p.x, y: p.z }; }) }));
const woods = [
  { kind: "polygon" as const, points: [...east, { x: HALF, y: HALF }, { x: HALF, y: -HALF }] },
  { kind: "polygon" as const, points: [...west, { x: -HALF, y: HALF }, { x: -HALF, y: -HALF }] },
];

export default file.terrain({
  source: { kind: "heightfield", field: { columns: COLUMNS, rows: COLUMNS, heights } },
  generate: {
    size: { x: SIZE, y: SIZE }, columns: COLUMNS, rows: COLUMNS, seed: 23,
    stages: [
      { kind: "water", source: 45000, width: 4.2, maxWidth: 6.5, depth: 0.45, maxDepth: 0.8, bank: 2, freeboard: 0.5, roughness: 0.05, minLength: 100, lakeArea: 4000, rock: 3 },
      {
        kind: "roads", paths: PATHS, ford: 45000, deep: 45000,
        cost: { bridge: 26 }, smooth: 7, camber: 0.7,
        stoneBridge: {
          span: 8, rise: 0.45, pier: 1, ring: 0.36, cover: 0.3, abutment: 2.5, footing: 1.2, parapet: 0.55, parapetWidth: 0.3,
          masonry: { course: 0.26, length: 0.5, vary: 0.4, bed: 0.25, joint: 0.012, recess: 0.02, ease: 0.02, rough: 0.025, relief: 0.012, chip: 0.2, chipSize: 0.05, tone: 0.35, hue: 0.06 },
        },
        section: {
          parts: [
            { name: "deck", width: 1.15, top: { x: 0.05, y: 0.02 }, layer: 4 },
            { name: "verge", width: 0.55, top: { x: 0.0, y: -0.02 }, layer: 5 },
          ],
          cutSlope: 1.6, fillSlope: 1.2, reach: 5, round: 0.6,
        },
        vary: { seed: 3, wavelength: 14, width: 0.28, height: 0.4, wander: 0.2, ragged: 0.5, holes: 0, mud: 0 },
      },
      {
        kind: "materials",
        breakup: { wavelength: 18, octaves: 5 },
        rules: [
          { layer: 0, bands: [{ input: "slope", max: 42, fade: 8, breakup: 9 }] },
          { layer: 1, bands: [{ input: "slope", min: 38, max: 60, fade: 8, breakup: 9 }], weight: 1.4 },
          { layer: 2, bands: [{ input: "water", max: 1.2, fade: 1.6, breakup: 2.2 }], weight: 6 },
          { layer: 3, bands: [{ input: "slope", min: 50, fade: 5, breakup: 8 }], weight: 2.4 },
        ],
      },
      // The forest's floor, up to where the slope is rock.
      { kind: "edit", mask: { areas: woods, falloff: 5, breakup: { reach: 7, wavelength: 16, octaves: 4 }, maxSlope: 48, slopeFade: 6 }, edits: woods.map((area) => ({ kind: "paint" as const, layer: 1, area, falloff: 6, strength: 0.92 })) },
      // The fields' treads by what they bear; the walls between them keep their grass.
      ...HOLDINGS.map((h, i) => {
        const area = { kind: "polygon" as const, points: h.points };
        return { kind: "edit" as const, mask: { areas: [area], falloff: 0.8, maxSlope: 17, slopeFade: 8, breakup: { reach: 2.4, wavelength: 7, octaves: 3, seed: i } }, edits: [{ kind: "paint" as const, layer: h.bears === "rice" ? 7 : h.bears === "stubble" ? 8 : 6, area: { ...area }, falloff: 3, strength: 0.94 }] };
      }),
      { kind: "edit", edits: beds.map((area) => ({ kind: "paint" as const, layer: 6, area, falloff: 0.7 })) },
      { kind: "edit", mask: { areas: yards, falloff: 0.8, breakup: { reach: 0.9, wavelength: 3, octaves: 3 } }, edits: yards.map((area) => ({ kind: "paint" as const, layer: 5, area, falloff: 1.2 })) },
    ],
  },
  heightBlend: 0.25,
  layers: [
    { albedo: ref("base/textures/meadow"), normal: ref("base/textures/meadow#normal"), tile: 2, roughness: 0.95, macroTint: 0.9, macroColor: [1.5, 1.1, 0.6] },
    { albedo: ref("base/textures/humus"), normal: ref("base/textures/humus#normal"), tile: 2, roughness: 0.95, macroTint: 0.5 },
    { albedo: ref("base/textures/gravel"), normal: ref("base/textures/gravel#normal"), tile: 3, roughness: 0.85, heightContrast: 0.6, displacement: 0.08, cellVariation: 0.6 },
    { albedo: ref("base/textures/rock"), normal: ref("base/textures/rock#normal"), tile: 5, roughness: 0.88, triplanar: true, detail: 7, detailStrength: 0.6 },
    { albedo: ref("base/textures/cobble"), normal: ref("base/textures/cobble#normal"), tile: 3.7, roughness: 0.8, heightContrast: 0.6, displacement: 0.045, cellVariation: 0.5, macroTint: 0.3 },
    { albedo: ref("base/textures/earth"), normal: ref("base/textures/earth#normal"), tile: 2.2, roughness: 0.95, macroTint: 0.4, macroColor: [1.15, 1.02, 0.85] },
    // Dug garden earth.
    { albedo: ref("base/textures/humus"), normal: ref("base/textures/humus#normal"), color: [1.15, 1.05, 0.95], tile: 1.6, roughness: 0.95, displacement: 0.03 },
    // Under the ripe rice, as gold as it is; and between the stubble, strewn with straw.
    { albedo: ref("base/textures/earth"), normal: ref("base/textures/earth#normal"), color: [1.75, 1.75, 0.9], tile: 1.6, roughness: 0.95, macroTint: 0.5, macroColor: [1.1, 1.15, 0.8] },
    { albedo: ref("base/textures/earth"), normal: ref("base/textures/earth#normal"), color: [1.25, 1.3, 1.1], tile: 1.8, roughness: 0.95, macroTint: 0.5 },
  ],
});
