import { file, ref } from "@origingame/engine/author";
import { type Flat, LAKE, ROAD, ROAD_LINE, SIZE, SNOW, STREAM, WIND, WOODS } from "../../lib/route.ts";
import { STAGE } from "../../lib/stage.ts";

/** The terrain's layers, by what they are. */
const TUSSOCK = 0, ROCK = 1, COBBLE = 2, TRACK = 3, WOOD = 4, SCREE = 5, RUT = 6, MUD = 7, LOOSE = 8, FIRN = 9, THAW = 10, SLUSH = 11, MIRE = 12, HEAP = 13, CROWN = 14, SHINGLE = 15;
/** The stretch of road that is cut through the snow. */
const SNOW_ROAD = ROAD_LINE.filter((p) => p.x < -225 && p.y < STAGE.snow + 12);
/** The ditches either side of the road where the snow melts, and the four places they end. */
const MELT = (() => {
  const [at, reach] = STAGE.melt as [number, number, number], sides: [Flat[], Flat[]] = [[], []];
  let along = 0;
  ROAD_LINE.forEach((p, i) => {
    const a = ROAD_LINE[i - 1] ?? p, b = ROAD_LINE[i + 1] ?? p, long = Math.hypot(b.x - a.x, b.y - a.y);
    along += Math.hypot(p.x - a.x, p.y - a.y);
    if (Math.abs(along - at) < reach + 6) [-5.4, 5.4].forEach((out, side) => sides[side]!.push({ x: p.x - ((b.y - a.y) / long) * out, y: p.y + ((b.x - a.x) / long) * out }));
  });
  return { sides, ends: sides.flatMap((side) => [side[0]!, side[side.length - 1]!]) };
})();
/** A line `out` metres either side of the road's along each of `runs`, stretches of it in metres from its start. */
const beside = (out: number, runs: readonly (readonly [number, number])[]) => runs.flatMap(([from, to]) => [-out, out].map((off) => {
  let along = 0;
  const points = ROAD_LINE.flatMap((p, i) => {
    const a = ROAD_LINE[i - 1] ?? p, b = ROAD_LINE[i + 1] ?? p, long = Math.hypot(b.x - a.x, b.y - a.y);
    along += Math.hypot(p.x - a.x, p.y - a.y);
    return along < from || along > to ? [] : [{ x: p.x - ((b.y - a.y) / long) * off, y: p.y + ((b.x - a.x) / long) * off }];
  });
  return { kind: "path", points } as const;
}));
/** Where the road is gravel and not mud, water or snow. */
const GRAVEL = [[0, STAGE.along.mud[0]! - 10], [STAGE.along.mud[1]! + 10, STAGE.along.ford[0]! - 14], [STAGE.along.ford[1]! + 14, STAGE.along.slush[0]! - 20]] as const;
/** A road the graders have rolled hard: it does not give, but its grit still flies. */
const GRADED = { ground: "dirt", soft: { depth: 0 } } as const;
/** A layer of photographed ground, its height in its colour's alpha. */
const ground = (name: string) => ({ albedo: ref(`base/ground/${name}`), normal: ref(`base/ground/${name}-normal`) });

// The floor of the valley the stage crosses: moraine under beech, a bog in it,
// gravel flats, a glacial stream and the lake it leaves. tools/heights.py
// makes the heights; the road is graded into them here.
export default file.terrain({
  source: { kind: "image", source: "assets/terrain/valley.png", height: [719, 847] },
  generate: {
    size: SIZE, columns: SIZE.x + 1, rows: SIZE.y + 1, seed: 27,
    stages: [
      { kind: "edit", edits: [
        ...WOODS.map((w) => ({ kind: "paint", layer: WOOD, falloff: w.falloff, area: { kind: "circle", centre: w.centre, radius: w.radius } }) as const),
        { kind: "paint", layer: COBBLE, falloff: 14, area: { kind: "path", points: STREAM, width: STAGE.streamWidth * 3.4 } },
        { kind: "paint", layer: COBBLE, falloff: 5, area: { kind: "polygon", points: LAKE } },
      ] },
      // Snow lies over the valley's head. Along its edge the wind and the thaw have left it in drifts, with turf and stones
      // bare between them, and a rotten crust round each.
      // Outside it lies the ground it has just left: sodden, bare, with the last of it in the hollows.
      ...([[SLUSH, 3, 7], [THAW, 7, 0], [FIRN, 2, 0]] as const).map(([layer, falloff, out]) => ({
        kind: "edit", mask: { areas: [{ kind: "polygon", points: SNOW.map((p) => ({ x: p.x, y: p.y + (p.y > -700 ? out : 0) })) }], falloff, breakup: { reach: 85, wavelength: 24, octaves: 5, stretch: 2.4, azimuth: WIND, seed: 5 } },
        edits: [{ kind: "paint", layer, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 2000 } }],
      }) as const),
      // Beside the road the snow lies as the plough and the wheels have thrown it.
      {
        kind: "edit", mask: { areas: [{ kind: "path", points: SNOW_ROAD, width: 13 }], falloff: 1.5, breakup: { reach: 9, wavelength: 17, octaves: 5, seed: 12 } },
        edits: [{ kind: "paint", layer: HEAP, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 2000 } }],
      },
      {
        kind: "roads", paths: [ROAD], smooth: 8,
        vary: { seed: 4, height: 0.25, mudLayer: MUD, mud: 0.35, rock: 0, holes: 2, holeLength: 4, holeDepth: 0.1, ragged: 2.4 },
        surfaces: [
          // Under the trees no grader comes: broken stone in the wheels' lines, leaves drifted along the sides.
          { layer: SHINGLE, parts: ["rut", "deck"], from: 0, to: STAGE.along.wood, fade: 30 },
          { layer: WOOD, parts: ["berm", "verge"], from: 0, to: STAGE.along.wood, share: 0.7, length: 11, fade: 8 },
          // Out in the open the stones leave no turf between the wheels, only tufts.
          { layer: LOOSE, parts: ["crown"], from: STAGE.along.wood, to: STAGE.along.slush[0], fade: 5 },
          { layer: MUD, from: STAGE.along.mud[0], to: STAGE.along.mud[1], fade: 14 },
          { layer: COBBLE, from: STAGE.along.ford[0], to: STAGE.along.ford[1], fade: 8 },
          // The wheels have cut through the snow to the earth, and drag its mud out onto the gravel; the drifts lap back over the road's sides.
          { layer: SLUSH, parts: ["crown", "deck"], from: STAGE.along.slush[0], to: STAGE.along.slush[1], fade: 26 },
          { layer: MIRE, parts: ["rut"], from: STAGE.along.slush[0] - 24, to: STAGE.along.slush[1], fade: 22 },
          { layer: HEAP, parts: ["berm", "verge"], from: STAGE.along.slush[0], to: STAGE.along.slush[1], fade: 12 },
        ],
        section: {
          under: "shaped", clearance: 0, cutSlope: 0.9, fillSlope: 0.4, reach: 12, round: 2.5,
          // The wheels have swept two packed lines clean: turf has grown up between them, and what they threw lies in a bank outside.
          parts: [
            { name: "crown", width: 0.62, top: { x: 0.12, y: 0.05 }, layer: CROWN, on: "ground" },
            { name: "rut", width: 0.63, top: { x: -0.045, y: -0.045 }, layer: RUT, on: "ground" },
            { name: "deck", width: 1.35, top: { x: 0.02, y: 0.03 }, layer: TRACK, on: "ground" },
            { name: "berm", width: 1, top: { x: 0.17, y: 0.06 }, layer: LOOSE, on: "ground" },
            { name: "verge", width: 1.2, top: { x: 0, y: -0.14 }, layer: SCREE, on: "ground" },
          ],
        },
      },
      // What the wheels throw off the road piles up along it in heaps, never one bank; and inside that they have swept
      // the loose stone into bands.
      {
        kind: "edit", mask: { areas: beside(3.4, GRAVEL).map((a) => ({ ...a, width: 0.9 })), falloff: 0.9, breakup: { reach: 1.7, wavelength: 6, octaves: 3, seed: 61 } },
        edits: [{ kind: "raise", amount: 0.26, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 2000 } }],
      },
      {
        kind: "edit", mask: { areas: beside(2.4, [[STAGE.along.wood, GRAVEL[1][1]], GRAVEL[2]]).map((a) => ({ ...a, width: 0.3 })), falloff: 0.6, breakup: { reach: 1.3, wavelength: 6, stretch: 1, octaves: 3, seed: 63 } },
        edits: [{ kind: "paint", layer: SCREE, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 2000 } }],
      },
      // The snow and the earth have slumped into the ditches, so what melts stands in pools and not in a channel.
      {
        kind: "edit", mask: { areas: MELT.sides.map((points) => ({ kind: "path", points, width: 1.6 }) as const), falloff: 1.4, breakup: { reach: 3.4, wavelength: 8, octaves: 3, seed: 31 } },
        edits: [{ kind: "raise", amount: 0.3, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 2000 } }],
      },
      { kind: "edit", edits: MELT.ends.map((centre) => ({ kind: "raise", amount: 0.3, falloff: 3, area: { kind: "circle", centre, radius: 2.5 } }) as const) },
      {
        kind: "materials", moisture: { flow: 0.6, noise: 0.5 }, breakup: { wavelength: 24, octaves: 5 },
        rules: [
          { layer: TUSSOCK, bands: [{ input: "slope", max: 34, fade: 8, breakup: 6 }] },
          { layer: SCREE, bands: [{ input: "slope", min: 34, max: 90, fade: 8, breakup: 6 }] },
          { layer: SCREE, weight: 0.8, bands: [{ input: "noise", min: 0.3, fade: 0.25 }] },
        ],
      },
    ],
  },
  heightBlend: 0.3,
  tracks: { bright: 0.07, smooth: 0.25, depth: 0.012, loose: 0.08, ragged: 0.6, wet: 0.5 },
  layers: [
    { ...ground("tussock"), roughness: 0.96, tile: 1.6, macroRelief: 0.5, macroTint: 0.55, displacement: 0.03, surfaceTag: 1 },
    { ...ground("rock"), roughness: 0.88, tile: 4, triplanar: true, bedding: 2.4, surfaceTag: 2 },
    { ...ground("cobble"), roughness: 0.82, tile: 2.2, displacement: 0.09, surfaceTag: 3, ground: "dirt", soft: { depth: 0, dust: 0.3 } },
    { ...ground("track"), roughness: 0.95, tile: 4, displacement: 0.018, surfaceTag: 4, ...GRADED },
    { ...ground("wood"), roughness: 0.95, tile: 3, macroTint: 0.35, displacement: 0.07, surfaceTag: 1 },
    { ...ground("scree"), roughness: 0.92, tile: 2, displacement: 0.05, surfaceTag: 3, ground: "dirt", soft: { depth: 0, dust: 0.6 } },
    { ...ground("rut"), roughness: 0.9, tile: 2.5, displacement: 0.012, surfaceTag: 4, ...GRADED },
    { ...ground("mud"), roughness: 0.6, tile: 2.6, displacement: 0.08, surfaceTag: 5, ground: "mud", soft: { depth: 0.1, firmness: 140 } },
    { ...ground("loose"), roughness: 0.96, tile: 1.3, displacement: 0.05, surfaceTag: 4, ground: "dirt", soft: { depth: 0.04 } },
    { ...ground("firn"), roughness: 0.7, tile: 12, antiTiling: 0, cover: 0.6, macroRelief: 0.4, macroTint: 0.08, displacement: 0.1, surfaceTag: 6, ground: "snow", soft: { depth: 0.08, firmness: 60 } },
    { ...ground("thaw"), roughness: 0.8, tile: 3.1, antiTiling: 0, cover: 0.8, displacement: 0.05, surfaceTag: 6, ground: "snow", soft: { depth: 0.09, firmness: 80, dark: 0.35, gloss: 0.3, dust: 0.6 } },
    { ...ground("slush"), roughness: 0.45, macroTint: 0.3, tile: 3.7, displacement: 0.02, surfaceTag: 7, ground: "snow", soft: { depth: 0.06, firmness: 150, dark: 0.62, gloss: 0.25, dust: 0.75 } },
    { ...ground("mud"), color: [1.05, 1, 0.95], roughness: 0.5, tile: 1.9, displacement: 0.04, surfaceTag: 7, ground: "snow", soft: { depth: 0.07, firmness: 150, dark: 0.35, gloss: 0.35, dust: 0.75 } },
    { ...ground("heap"), roughness: 0.75, tile: 3.2, antiTiling: 0.5, cover: 0.3, macroTint: 0.12, normalStrength: 0.75, displacement: 0.14, surfaceTag: 6, ground: "snow", soft: { depth: 0.08, firmness: 60 } },
    { ...ground("crown"), roughness: 0.96, tile: 1.8, displacement: 0.05, surfaceTag: 4, ground: "dirt", soft: { depth: 0, dust: 0.5 } },
    { ...ground("shingle"), roughness: 0.93, tile: 1.9, displacement: 0.06, surfaceTag: 4, ...GRADED },
  ],
});
