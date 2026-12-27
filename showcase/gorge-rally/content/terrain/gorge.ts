import { file } from "@origingame/engine/author";
import { CHANNEL, DITCHES, PASS, ROAD, SIZE, VALLEY } from "../../lib/route.ts";

/** The terrain's layers, by what they are. */
const MEADOW = 0, ROCK = 1, GRAVEL = 2, TRACK = 3, WOOD = 4, SCREE = 5, RUT = 6, MUD = 7, TALUS = 8;

const CLIFFS = {
  kind: "cliffs", slope: 50, layer: ROCK, apron: SCREE, talus: 0.22, batter: 9,
  rocks: [{ share: 5 }, { share: 2, color: { r: 1.25, g: 1.02, b: 0.8 } }, { share: 1.2, color: { r: 0.72, g: 0.7, b: 0.7 } }],
  weathering: { years: 900, rain: 0.45, seep: 0.2, stainYears: 300, mossYears: 1800 },
} as const;

export default file.terrain({
  generate: {
    size: SIZE, columns: SIZE.x + 1, rows: SIZE.y + 1, seed: 27,
    noise: { minHeight: 48, maxHeight: 205, octaves: 6, frequency: 2.6, gain: 0.46, warp: 0.12, mask: { kind: "ridge", strength: 0.45 } },
    strata: { thickness: 11, hard: 0.55, cliff: 74, dip: 4, azimuth: 35, fold: 5, foldLength: 420 },
    stages: [
      { kind: "channels", lines: VALLEY },
      // Spurs and gullies down the valley's sides, before the streams work on them.
      { kind: "gullies", wavelength: 90, octaves: 4, strength: 0.09, fadeBottom: 46, fadeTop: 80 },
      { kind: "erosion", steps: 40 },
      { kind: "channels", lines: [{ points: CHANNEL, width: 46, depth: 0 }, { points: PASS, width: 130, depth: 0 }, ...DITCHES.map((points) => ({ points, width: 12, depth: 0 }))] },
      { kind: "thermal", talus: 34, iterations: 14 },
      { kind: "water", source: 230000, width: 7.5, maxWidth: 17, depth: 0.45, maxDepth: 1.5, bank: 3, freeboard: 0.8, lakeArea: 1e9 },
      {
        kind: "roads", paths: [ROAD], smooth: 26, ford: 230000, deep: 700000, camber: 0.5,
        cost: { bridge: 90 },
        vary: { seed: 4, mudLayer: MUD, rockLayer: ROCK, holes: 2, holeLength: 4, holeDepth: 0.25 },
        section: {
          under: "shaped", clearance: 0, cutSlope: 1.3, fillSlope: 0.55, reach: 26, round: 2.5,
          parts: [
            { name: "deck", width: 0.55, top: { x: 0.05, y: 0.02 }, layer: TRACK, on: "ground" },
            { name: "rut", width: 0.75, top: { x: -0.03, y: -0.03 }, layer: RUT, on: "ground" },
            { name: "deck", width: 1.9, top: { x: 0.03, y: 0 }, layer: TRACK, on: "ground" },
            { name: "verge", width: 1.4, top: { x: 0, y: -0.12 }, layer: GRAVEL, on: "ground" },
            { name: "ditch", width: 1.1, top: { x: -0.5, y: -0.45 }, layer: SCREE, on: "ground", beside: "cut" },
            { name: "paving", width: 3.2, top: { x: 0.05, y: 0 }, on: "bridge" },
          ],
        },
        stoneBridge: { span: 8, rise: 0.42, pier: 1.6, parapet: 0.8, parapetWidth: 0.45, masonry: { course: 0.34, length: 0.62, relief: 0, rough: 0.03, tone: 0.3, hue: 0.12, chip: 0.2, chipSize: 0.05 } },
      },
      // What the road passes under is cut leaf by leaf; the rock it looks across at in whole beds;
      // past that the hills are bare ground.
      {
        ...CLIFFS, step: 1.6, height: 6, bed: 2.4, joint: 4, fracture: 0, disorder: 0.45, relief: 0.6, lamina: 1.2, etch: 0.1, wear: 0.04, swell: 0.03,
        mask: { areas: [{ kind: "path", points: ROAD, width: 70 }] },
      },
      {
        ...CLIFFS, step: 6, height: 16, bed: 6, joint: 12, fracture: 0, disorder: 0.35, relief: 1.1, lamina: 6, etch: 0, wear: 0, swell: 0,
        mask: { areas: [{ kind: "path", points: ROAD, width: 280 }] },
      },
      // The hillsides past what loose earth lies on: gullies, and ledges between them.
      { kind: "slopes" },
      {
        kind: "materials",
        moisture: { flow: 0.6, noise: 0.5 },
        breakup: { wavelength: 34, octaves: 5 },
        rules: [
          { layer: MEADOW, bands: [{ input: "slope", max: 27, fade: 6, breakup: 5 }, { input: "rock", max: 0.3, fade: 0.3 }] },
          { layer: WOOD, weight: 1.6, bands: [{ input: "slope", max: 34, fade: 6, breakup: 5 }, { input: "height", min: 64, max: 150, fade: 12, breakup: 14 }, { input: "rock", max: 0.3, fade: 0.3 }] },
          { layer: SCREE, bands: [{ input: "slope", min: 27, max: 41, fade: 5, breakup: 5 }, { input: "rock", max: 0.4, fade: 0.3 }, { input: "rubble", max: 0.4, fade: 0.25 }] },
          { layer: TALUS, bands: [{ input: "rubble", min: 0.6, fade: 0.25 }, { input: "slope", min: 20, max: 41, fade: 6, breakup: 5 }] },
          { layer: ROCK, weight: 2, bands: [{ input: "rock", min: 0.6, fade: 0.35 }] },
          { layer: GRAVEL, weight: 4, bands: [{ input: "water", max: 5, fade: 5, breakup: 3 }] },
        ],
      },
    ],
  },
  heightBlend: 0.25,
  layers: [
    { color: [0.13, 0.12, 0.05], roughness: 0.95, tile: 3, surfaceTag: 1 },
    { color: [0.24, 0.19, 0.14], roughness: 0.88, tile: 4, triplanar: true, bedding: 2.4, surfaceTag: 2 },
    { color: [0.2, 0.18, 0.15], roughness: 0.85, tile: 2.4, surfaceTag: 3 },
    { color: [0.22, 0.15, 0.09], roughness: 0.93, tile: 3, surfaceTag: 4 },
    { color: [0.09, 0.07, 0.04], roughness: 0.95, tile: 3, surfaceTag: 1 },
    { color: [0.27, 0.21, 0.15], roughness: 0.92, tile: 3, surfaceTag: 3 },
    { color: [0.16, 0.105, 0.06], roughness: 0.9, tile: 2.5, surfaceTag: 4 },
    { color: [0.1, 0.068, 0.04], roughness: 0.55, tile: 2.5, surfaceTag: 4 },
    { color: [0.25, 0.2, 0.15], roughness: 0.9, tile: 4.5, surfaceTag: 3 },
  ],
});
